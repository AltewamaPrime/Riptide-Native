//! Maps, binds and starts the title. This is the live runner: it launches the
//! user's own executable in this process and writes a loader report.
//!
//! ```text
//! cargo run -p riptide-loader --example run -- --exe <exe> --cache <dir>
//! ```
//!
//! The cache directory must be outside the repository; it receives the patched
//! copy and the report. The title's own folder is read for its DLLs. Nothing
//! is copied into the repository.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use riptide_loader::boot::BootResolver;
use riptide_loader::{UnimplementedPolicy, prepare, win};
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH,
    EXCEPTION_POINTERS, FlushInstructionCache, RtlCaptureStackBackTrace,
    SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_IMAGE, MEM_MAPPED, MEM_PRIVATE, MEMORY_BASIC_INFORMATION,
    PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS, VirtualProtect, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const STATUS_BREAKPOINT: i32 = 0x8000_0003_u32 as i32;
const TRACE_PROBES: &[(usize, &str)] = &[
    (0x24784db, "direct create (0x431b77d)"),
    (0x2478540, "direct 0x431b708"),
    (0x19f4f54, "assert check AL"),
    (0x2478559, "direct call (0x431b70f)"),
    (0x24785bc, "direct 0x5f3fd80"),
    (0x247863a, "direct 0x55dea0c"),
    (0x24786be, "direct 0x5f3fcc0"),
    (0x24786e1, "direct 0x5f40580"),
    (0x247870d, "site d0 arg1"),
    (0x2478731, "site d0 arg2"),
    (0x2478758, "site d0 arg3"),
    (0x247878a, "site 40"),
    (0x2478713, "virtual [rax+0xd0] arg1"),
    (0x2478737, "virtual [rax+0xd0] arg2"),
    (0x247875e, "virtual [rax+0xd0] arg3"),
    (0x2478791, "virtual [rax+0x40]"),
    (0x24787e7, "cont 5a86180"),
    (0x2478818, "cont v180 a1"),
    (0x2478858, "cont v180 a2"),
    (0x2478898, "cont v180 a3"),
    (0x24788d8, "cont v180 a4"),
    (0x24788f1, "cont 4f97130 a1"),
    (0x24788fc, "cont 2472560 a1"),
    (0x247890e, "cont 5a86180 a2"),
    (0x2478924, "cont 4f97130 a2"),
    (0x247892f, "cont 2472560 a2"),
    (0x2478941, "cont 5a86180 a3"),
    (0x2478957, "cont 4f97130 a3"),
    (0x2478962, "cont 2472560 a3"),
    (0x2478974, "cont 5a86180 a4"),
    (0x247898a, "cont 4f97130 a4"),
    (0x2478995, "cont 2472560 a4"),
    (0x2478b30, "check b30"),
    (0x2478b77, "check b77"),
    (0x2478bd0, "check bd0"),
    (0x2478c3e, "check c3e"),
    (0x2478c76, "check c76"),
    (0x2478cc5, "check cc5"),
    (0x2478dea, "check dea"),
];

#[derive(Clone, Copy)]
struct TraceProbe {
    address: usize,
    original: u8,
    label: &'static str,
}

static INSTALLED_PROBES: Mutex<Vec<TraceProbe>> = Mutex::new(Vec::new());

fn install_trace_probes(base: usize) {
    if std::env::var_os("RIPTIDE_TRACE_PROBES").is_none_or(|value| value != "1") {
        return;
    }
    let mut probes = INSTALLED_PROBES
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    for &(rva, label) in TRACE_PROBES {
        let address = base + rva;
        let mut old = 0u32;
        // SAFETY: the title image page; we restore the original byte on first hit.
        let ok = unsafe {
            VirtualProtect(
                address as *const core::ffi::c_void,
                1,
                PAGE_EXECUTE_READWRITE,
                &mut old,
            )
        };
        if ok == 0 {
            eprintln!("TRACE probe {label} at {address:#x} protect failed");
            continue;
        }
        let original = unsafe { *(address as *const u8) };
        unsafe { *(address as *mut u8) = 0xCC };
        unsafe {
            VirtualProtect(address as *const core::ffi::c_void, 1, old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), address as *const core::ffi::c_void, 1);
        }
        probes.push(TraceProbe {
            address,
            original,
            label,
        });
        eprintln!("TRACE probe {label} at {address:#x} (was {original:#x})");
    }
}

fn take_trace_probe(rip: usize) -> Option<TraceProbe> {
    let mut probes = INSTALLED_PROBES
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let index = probes.iter().position(|probe| probe.address == rip)?;
    Some(probes.remove(index))
}

fn restore_trace_probe(probe: TraceProbe) {
    let mut old = 0u32;
    // SAFETY: the same title image page; the original byte is restored once.
    unsafe {
        if VirtualProtect(
            probe.address as *const core::ffi::c_void,
            1,
            PAGE_EXECUTE_READWRITE,
            &mut old,
        ) != 0
        {
            *(probe.address as *mut u8) = probe.original;
            VirtualProtect(probe.address as *const core::ffi::c_void, 1, old, &mut old);
            FlushInstructionCache(
                GetCurrentProcess(),
                probe.address as *const core::ffi::c_void,
                1,
            );
        }
    }
}

const STATUS_ACCESS_VIOLATION: i32 = 0xC000_0005_u32 as i32;
const STATUS_ILLEGAL_INSTRUCTION: i32 = 0xC000_001D_u32 as i32;
const STATUS_STACK_OVERFLOW: i32 = 0xC000_00FD_u32 as i32;
const STATUS_INT_DIVIDE_BY_ZERO: i32 = 0xC000_0094_u32 as i32;
const STATUS_PRIVILEGED_INSTRUCTION: i32 = 0xC000_0096_u32 as i32;
const FIRST_CHANCE_LIMIT: usize = 64;
const BREAKPOINT_DUMP: usize = 0x40;
static FIRST_CHANCE: AtomicUsize = AtomicUsize::new(0);

fn memory_kind(address: usize) -> String {
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
    // SAFETY: plain query of our own process address space.
    if unsafe { VirtualQuery(address as *const _, &mut info, size) } == 0 {
        return "unmapped".to_string();
    }
    match info.Type {
        MEM_IMAGE => format!("title image {}", riptide_loader::boot::describe(address)),
        MEM_MAPPED => "mapped view".to_string(),
        MEM_PRIVATE => "private/heap".to_string(),
        other => format!("memory type {other:#x}"),
    }
}

fn readable(address: usize) -> bool {
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
    // SAFETY: plain query of our own process address space.
    if unsafe { VirtualQuery(address as *const _, &mut info, size) } == 0 {
        return false;
    }
    info.State == MEM_COMMIT && info.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
}

fn runner_range() -> (usize, usize) {
    static RANGE: std::sync::OnceLock<(usize, usize)> = std::sync::OnceLock::new();
    *RANGE.get_or_init(|| {
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
        // SAFETY: our own function is a valid address in this process.
        unsafe { VirtualQuery(breakpoint_context as *const _, &mut info, size) };
        (info.AllocationBase as usize, info.RegionSize)
    })
}

fn rsi_owner(rsi: usize) -> String {
    if let Some(owner) = riptide_loader::hle::owner(rsi) {
        return owner.to_string();
    }
    let (start, len) = runner_range();
    if rsi >= start && rsi < start.saturating_add(len) {
        return "runner".to_string();
    }
    memory_kind(rsi)
}

fn dump_rsi(rsi: usize) {
    if !readable(rsi) || !readable(rsi.saturating_add(BREAKPOINT_DUMP - 1)) {
        eprintln!("BREAKPOINT rsi={rsi:#x} unreadable");
        return;
    }
    // SAFETY: readable checked the whole range.
    let bytes = unsafe { std::slice::from_raw_parts(rsi as *const u8, BREAKPOINT_DUMP) };
    for row in 0..BREAKPOINT_DUMP / 16 {
        let at = row * 16;
        let hex: String = bytes[at..at + 16]
            .iter()
            .map(|byte| format!("{byte:02x} "))
            .collect();
        eprintln!("BREAKPOINT rsi+{at:#04x}: {hex}");
    }
    let field = u32::from_le_bytes(bytes[0xc..0x10].try_into().expect("four bytes"));
    eprintln!(
        "BREAKPOINT rsi+0xc={field:#x} {}",
        if field == 0 { "ZERO" } else { "nonzero" }
    );
    let vtable = u64::from_le_bytes(bytes[0..8].try_into().expect("eight bytes")) as usize;
    eprintln!(
        "BREAKPOINT [rsi]={vtable:#x} {} vtable_owner={:?}",
        riptide_loader::boot::describe(vtable),
        riptide_loader::hle::vtable_owner(vtable)
    );
}

/// Scans bytes for UTF-16 or ASCII path-like strings. The title builds paths in
/// caller locals, heap buffers and static key buffers; the assert context is where
/// each can still be recovered.
fn scan_paths(bytes: &[u8], label: &str, seen: &mut std::collections::HashSet<String>) {
    let note = |text: &str, seen: &mut std::collections::HashSet<String>| {
        let path_like = text.contains(":\\")
            || text.contains(":/")
            || text.contains("LocalDumps")
            || text.contains(".rpf")
            || text.contains(".pak");
        if text.len() >= 4 && path_like && seen.insert(text.to_string()) {
            eprintln!("BREAKPOINT path {label}: {text}");
        }
    };
    for offset in 0..bytes.len().saturating_sub(2) {
        let mut text = String::new();
        let mut at = offset;
        while at + 1 < bytes.len() {
            let unit = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
            if unit == 0 || !(32..=126).contains(&unit) || text.len() >= 200 {
                break;
            }
            text.push(unit as u8 as char);
            at += 2;
        }
        note(&text, seen);
    }
    for offset in 0..bytes.len() {
        let mut text = String::new();
        for &byte in &bytes[offset..] {
            if byte == 0 || !(32..=126).contains(&byte) || text.len() >= 200 {
                break;
            }
            text.push(byte as char);
        }
        note(&text, seen);
    }
}

fn dump_paths_at(
    address: usize,
    len: usize,
    label: &str,
    seen: &mut std::collections::HashSet<String>,
) {
    if len == 0 || !readable(address) || !readable(address.saturating_add(len - 1)) {
        return;
    }
    // SAFETY: readable checked the whole range.
    let bytes = unsafe { std::slice::from_raw_parts(address as *const u8, len) };
    scan_paths(bytes, label, seen);
}

fn dump_context_paths(context: &windows_sys::Win32::System::Diagnostics::Debug::CONTEXT) {
    let mut seen = std::collections::HashSet::new();
    dump_paths_at(context.Rsp as usize, 0x4000, "stack", &mut seen);
    for (name, value) in [
        ("rax", context.Rax),
        ("rbx", context.Rbx),
        ("rcx", context.Rcx),
        ("rdx", context.Rdx),
        ("rsi", context.Rsi),
        ("rdi", context.Rdi),
        ("r8", context.R8),
        ("r9", context.R9),
        ("r10", context.R10),
        ("r11", context.R11),
        ("r12", context.R12),
        ("r13", context.R13),
        ("r14", context.R14),
        ("r15", context.R15),
    ] {
        dump_paths_at(value as usize, 0x200, name, &mut seen);
    }
    if let Some(base) = riptide_loader::boot::main_base() {
        for (rva, label) in [(0x74539f6usize, "key buffer"), (0x678d1bb, "key literal")] {
            dump_paths_at(base + rva, 0x200, label, &mut seen);
        }
    }
}

/// Logs the first frames and registers at a title breakpoint. The title installs its
/// own handler, so the unhandled-exception filter never sees these; a vectored handler
/// runs first, records the context, and passes the exception on unchanged.
unsafe extern "system" fn breakpoint_context(info: *mut EXCEPTION_POINTERS) -> i32 {
    if info.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let record = unsafe { (*info).ExceptionRecord };
    if record.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let code = unsafe { (*record).ExceptionCode };
    if matches!(
        code,
        STATUS_ACCESS_VIOLATION
            | STATUS_ILLEGAL_INSTRUCTION
            | STATUS_STACK_OVERFLOW
            | STATUS_INT_DIVIDE_BY_ZERO
            | STATUS_PRIVILEGED_INSTRUCTION
    ) {
        // The title's own crash handler catches the fault later; log the
        // first-chance record here, before it is transformed into a dump. The
        // resource watch's guard/AV handler is registered in front of this one,
        // so its handled faults never reach this line.
        let seen = FIRST_CHANCE.fetch_add(1, Ordering::Relaxed);
        if seen < FIRST_CHANCE_LIMIT {
            let at = unsafe { (*record).ExceptionAddress as usize };
            let info0 = unsafe { (*record).ExceptionInformation[0] };
            let info1 = unsafe { (*record).ExceptionInformation[1] };
            eprintln!(
                "EXCEPTION first code={code:#010x} rip={at:#x} {} info0={info0:#x} info1={info1:#x}",
                riptide_loader::boot::describe(at)
            );
            riptide_loader::hle::d3d12_xs::dump_behavior();
            let context = unsafe { (*info).ContextRecord };
            if !context.is_null() {
                unsafe {
                    eprintln!(
                        "EXCEPTION regs rax={:#x} rbx={:#x} rcx={:#x} rdx={:#x} rsi={:#x} rdi={:#x} rbp={:#x} rsp={:#x} r8={:#x} r9={:#x} r10={:#x} r11={:#x} r12={:#x} r13={:#x} r14={:#x} r15={:#x}",
                        (*context).Rax,
                        (*context).Rbx,
                        (*context).Rcx,
                        (*context).Rdx,
                        (*context).Rsi,
                        (*context).Rdi,
                        (*context).Rbp,
                        (*context).Rsp,
                        (*context).R8,
                        (*context).R9,
                        (*context).R10,
                        (*context).R11,
                        (*context).R12,
                        (*context).R13,
                        (*context).R14,
                        (*context).R15,
                    );
                }
            }
            let mut frames = [std::ptr::null_mut(); 8];
            // SAFETY: eight frames into our own stack; the array has room.
            let captured = unsafe {
                RtlCaptureStackBackTrace(
                    0,
                    frames.len() as u32,
                    frames.as_mut_ptr(),
                    std::ptr::null_mut(),
                )
            };
            for (index, frame) in frames.iter().take(captured as usize).enumerate() {
                let address = *frame as usize;
                eprintln!(
                    "EXCEPTION frame {index} {address:#x} {}",
                    riptide_loader::boot::describe(address)
                );
            }
        }
    }
    if code != STATUS_BREAKPOINT {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let context = unsafe { (*info).ContextRecord };
    let rip = if context.is_null() {
        unsafe { (*record).ExceptionAddress as usize }
    } else {
        unsafe { (*context).Rip as usize }
    };
    if code == STATUS_BREAKPOINT
        && let Some(probe) = take_trace_probe(rip)
    {
        let context = unsafe { (*info).ContextRecord };
        let (rax, rcx, rdx, r8, r9) = if context.is_null() {
            (0, 0, 0, 0, 0)
        } else {
            unsafe {
                (
                    (*context).Rax as usize,
                    (*context).Rcx as usize,
                    (*context).Rdx as usize,
                    (*context).R8 as usize,
                    (*context).R9 as usize,
                )
            }
        };
        if probe.label.starts_with("site ") {
            let object = if probe.label.contains("site d0") {
                rdx
            } else {
                rcx
            };
            let vtable = if object == 0 {
                0
            } else {
                // SAFETY: the call site holds a live object.
                unsafe { *(object as *const usize) }
            };
            eprintln!(
                "TRACE {} rip={rip:#x} object={object:#x} vtable={vtable:#x} object_at={} vtable_at={} rcx={rcx:#x} rdx={rdx:#x} r8={r8:#x} r9={r9:#x}",
                probe.label,
                riptide_loader::boot::describe(object),
                riptide_loader::boot::describe(vtable)
            );
        } else {
            eprintln!(
                "TRACE {} rip={rip:#x} rax={rax:#x} rcx={rcx:#x} rdx={rdx:#x} r8={r8:#x} r9={r9:#x}",
                probe.label
            );
        }
        restore_trace_probe(probe);
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    eprintln!(
        "BREAKPOINT rip={rip:#x} {}",
        riptide_loader::boot::describe(rip)
    );
    riptide_loader::hle::d3d12_xs::dump_behavior();
    if !context.is_null() {
        let rsi = unsafe { (*context).Rsi as usize };
        eprintln!("BREAKPOINT rsi={rsi:#x} owner={}", rsi_owner(rsi));
        dump_rsi(rsi);
        dump_context_paths(unsafe { &*context });
    }
    let mut frames = [std::ptr::null_mut(); 12];
    // SAFETY: twelve frames into our own stack; the array has room.
    let captured = unsafe {
        RtlCaptureStackBackTrace(
            0,
            frames.len() as u32,
            frames.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    for (index, frame) in frames.iter().take(captured as usize).enumerate() {
        let address = *frame as usize;
        eprintln!(
            "BREAKPOINT frame {index} {address:#x} {}",
            riptide_loader::boot::describe(address)
        );
    }
    EXCEPTION_CONTINUE_SEARCH
}

unsafe extern "system" fn entry_fault(info: *const EXCEPTION_POINTERS) -> i32 {
    if !info.is_null() {
        let record = unsafe { (*info).ExceptionRecord };
        if !record.is_null() {
            let rip = unsafe { (*record).ExceptionAddress as usize };
            eprintln!(
                "ENTRY FAULT rip={rip:#x} {}",
                riptide_loader::boot::describe(rip)
            );
            let code = unsafe { (*record).ExceptionCode };
            eprintln!("ENTRY FAULT code={code:#010x}");
            for import in riptide_loader::win::last_bound(5) {
                eprintln!("ENTRY FAULT last import {import}");
            }
        }
    }
    EXCEPTION_CONTINUE_SEARCH
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::io::stderr)
        .init();

    let mut exe = None;
    let mut cache = None;
    let mut no_entry = false;
    let mut runner_hash = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--exe" => exe = args.next().map(PathBuf::from),
            "--cache" => cache = args.next().map(PathBuf::from),
            "--no-entry" => no_entry = true,
            "--runner-hash" => runner_hash = args.next(),
            other => bail!(
                "unknown argument {other}; usage: --exe <path> --cache <dir> [--no-entry] [--runner-hash <sha256>]"
            ),
        }
    }
    let exe = exe.ok_or_else(|| anyhow::anyhow!("missing --exe"))?;
    let cache = cache.ok_or_else(|| anyhow::anyhow!("missing --cache"))?;
    run(&exe, &cache, no_entry, runner_hash)
}

fn run(exe: &Path, cache: &Path, no_entry: bool, runner_hash: Option<String>) -> Result<()> {
    std::fs::create_dir_all(cache).with_context(|| format!("creating {}", cache.display()))?;
    let bytes = std::fs::read(exe).with_context(|| format!("reading {}", exe.display()))?;
    let prepared = prepare(&bytes)?;
    let main = win::load(&prepared, cache)?;
    riptide_loader::hle::set_main_base(main.base());
    let title_dir = exe
        .parent()
        .ok_or_else(|| anyhow::anyhow!("the executable has no parent folder"))?;

    let wanted = |name: &str| {
        matches!(
            name,
            "bink2scarlett.dll"
                | "xboxbvhbuilder.dll"
                | "amd_fidelityfx_loader_xbox.dll"
                | "libhttpclient.gdk.dll"
                | "xcurl.dll"
        )
    };
    let dlls = win::load_title_dlls(main.info(), title_dir, cache, &wanted)?;
    let mut modules = vec![(
        "game_scarlett_master.exe".to_string(),
        main.base(),
        main.info().size_of_image as usize,
    )];
    for (name, dll) in &dlls {
        modules.push((name.clone(), dll.base(), dll.info().size_of_image as usize));
    }
    riptide_loader::boot::set_modules(modules);
    // SAFETY: installs process-wide filters; they only read and log. The vectored
    // handler runs before the title's own and does not change the exception.
    unsafe {
        AddVectoredExceptionHandler(1, Some(breakpoint_context));
        SetUnhandledExceptionFilter(Some(entry_fault));
    }
    install_trace_probes(main.base() as usize);
    let resolver = BootResolver::new(dlls.clone());

    let main_report = main.bind_imports(&resolver, UnimplementedPolicy::Report)?;
    let mut title_reports = Vec::new();
    for (name, dll) in &dlls {
        let report = dll
            .bind_imports(&resolver, UnimplementedPolicy::Report)
            .with_context(|| format!("binding {name}"))?;
        title_reports.push((name.clone(), report));
    }

    let report_path = cache.join("loader-report.txt");
    let mut report = File::create(&report_path)?;
    if let Some(hash) = &runner_hash {
        writeln!(report, "runner sha256={hash}")?;
    }
    writeln!(
        report,
        "mode: {}",
        if no_entry { "bind-only" } else { "entry" }
    )?;
    if no_entry && let Some(missing) = main_report.missing.first() {
        writeln!(report, "first missing: {}!{}", missing.dll, missing.symbol)?;
    }
    writeln!(
        report,
        "parsed: base={:#x} entry={:#x} imports={} sections={} tls={}",
        main.base(),
        main.info().entry_rva,
        main.info().import_count(),
        main.info().sections.len(),
        main.info()
            .tls
            .as_ref()
            .map_or(0, |tls| tls.callback_rvas.len())
    )?;
    writeln!(
        report,
        "bound: hle={} host={} title={} missing={}",
        main_report.hle,
        main_report.host,
        main_report.title,
        main_report.missing.len()
    )?;
    writeln!(report, "traps bound: {}", main_report.missing.len())?;
    for (name, title_report) in &title_reports {
        writeln!(
            report,
            "title {name}: hle={} host={} title={} missing={}",
            title_report.hle,
            title_report.host,
            title_report.title,
            title_report.missing.len()
        )?;
        for missing in &title_report.missing {
            writeln!(
                report,
                "missing: {name} wants {}!{}",
                missing.dll, missing.symbol
            )?;
        }
    }
    for missing in &main_report.missing {
        writeln!(report, "missing: {}!{}", missing.dll, missing.symbol)?;
    }
    report.flush()?;
    println!("report: {}", report_path.display());
    println!(
        "bound: hle={} host={} title={} missing={}",
        main_report.hle,
        main_report.host,
        main_report.title,
        main_report.missing.len()
    );
    if let Some(missing) = main_report.missing.first() {
        println!("first missing: {}!{}", missing.dll, missing.symbol);
    }
    if no_entry {
        println!("bind-only: entry not started");
        return Ok(());
    }

    // The console's fixed roots: G: is the package folder, T: is temporary storage.
    // This is a per-process DOS-device mapping, so the title's own path resolver
    // sees real drives and a host drive of the same letter is shadowed.
    let temp_root = cache.join("temp");
    let _mounts = riptide_loader::mounts::mount_fixed(title_dir, &temp_root)
        .context("mounting G: (package) and T: (temp) for the title")?;

    let main = Arc::new(main);
    // SAFETY: imports are bound, the image is mapped, and this is the one
    // title process. Entry runs until it returns or the process ends.
    let handle = unsafe { main.spawn_main(dlls) }?;
    let code = handle
        .join()
        .map_err(|_| anyhow::anyhow!("title-main thread panicked"))??;
    println!("entry returned {code}");
    Ok(())
}
