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
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use riptide_loader::boot::BootResolver;
use riptide_loader::{UnimplementedPolicy, prepare, win};
use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
};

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
    // SAFETY: installs a process-wide last-chance filter; it only reads and logs.
    unsafe { SetUnhandledExceptionFilter(Some(entry_fault)) };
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
