//! Parses a PE and prints the first loader report: parsed, a dry-run binding
//! classification, and the failure list.
//!
//! This does not bind or execute anything. It writes no IAT slot and launches no
//! process. The classification is a policy sketch for `riptide-loader`, not a
//! binding result.
//!
//! ```text
//! cargo run -p riptide-pe --example report -- <exe>
//! ```

use std::collections::BTreeMap;
use std::error::Error;

use riptide_pe::{ImageInfo, ImportSymbol};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Ours,
    Host,
    Title,
    Stub,
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Class::Ours => "ours",
            Class::Host => "host",
            Class::Title => "title",
            Class::Stub => "stub",
        }
    }
}

fn classify(dll: &str) -> Class {
    let dll = dll.to_ascii_lowercase();
    match dll.as_str() {
        // Console/GDK surfaces our runtime has to implement.
        "xmem.dll" | "d3d12_xs.dll" | "xg_xs.dll" | "xapu.dll" | "acphal.dll" | "chad.dll"
        | "xcrdapi.dll" | "gameinput.dll" => Class::Ours,
        // Windows and the redistributables beside the title.
        "advapi32.dll" | "bcrypt.dll" | "mfplat.dll" | "mfreadwrite.dll" | "msvcp140.dll"
        | "vcruntime140.dll" | "vcruntime140_1.dll" | "winhttp.dll" | "ws2_32.dll" => Class::Host,
        // DLLs the title ships and our loader maps like the image.
        "xboxbvhbuilder.dll"
        | "amd_fidelityfx_loader_xbox.dll"
        | "bink2scarlett.dll"
        | "libhttpclient.gdk.dll"
        | "xcurl.dll" => Class::Title,
        _ if dll.starts_with("api-ms-win-") || dll.starts_with("ext-ms-win-") => Class::Host,
        _ => Class::Stub,
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("usage: report <exe>")?;
    let bytes = std::fs::read(&path)?;
    let image = ImageInfo::parse(&bytes)?;

    println!("== parsed ==");
    println!("file: {path}");
    println!("machine: {:#06x}", image.machine);
    println!("image_base: {:#x}", image.image_base);
    println!("entry_rva: {:#x}", image.entry_rva);
    println!(
        "entry_file_offset: {}",
        image
            .rva_to_file_offset(image.entry_rva)
            .map(|offset| format!("{offset:#x}"))
            .unwrap_or_else(|| "none".to_owned())
    );
    println!("size_of_image: {:#x}", image.size_of_image);
    println!(
        "characteristics: {:#06x} (dll: {})",
        image.characteristics,
        image.is_dll()
    );
    println!(
        "subsystem: {} ({:#x})",
        image.subsystem_name(),
        image.subsystem
    );
    println!("dll_characteristics: {:#06x}", image.dll_characteristics);
    println!("stack_reserve: {:#x}", image.stack_reserve);
    println!("stack_commit: {:#x}", image.stack_commit);
    println!("sections: {}", image.sections.len());
    println!(
        "imports: {} modules, {} symbols",
        image.imports.len(),
        image.import_count()
    );
    println!("delay_imports: {} modules", image.delay_imports.len());
    println!("exports: {}", image.exports.len());
    for export in &image.exports {
        println!(
            "  export: {} ordinal {} rva {}",
            export.name.as_deref().unwrap_or("<none>"),
            export.ordinal,
            export
                .rva
                .map(|rva| format!("{rva:#x}"))
                .unwrap_or_else(|| "forwarded".to_owned())
        );
    }
    if let Some(tls) = &image.tls {
        println!(
            "tls: {} callbacks at {:?}",
            tls.callback_rvas.len(),
            tls.callback_rvas
                .iter()
                .map(|rva| format!("{rva:#x}"))
                .collect::<Vec<_>>()
        );
    } else {
        println!("tls: none");
    }
    println!("relocations: {}", image.has_relocations);
    println!("exception_table: {}", image.has_exception_table);
    println!("load_config: {}", image.has_load_config);
    println!(
        "codeview: {:?}",
        image.codeview.as_ref().map(|cv| cv.pdb_path.as_str())
    );

    println!("\n== bound (dry-run classification; no IAT writes) ==");
    let mut by_class: BTreeMap<Class, (usize, usize)> = BTreeMap::new();
    let mut by_dll: Vec<_> = image
        .imports
        .iter()
        .map(|module| {
            (
                classify(&module.dll),
                module.dll.as_str(),
                module.entries.len(),
            )
        })
        .collect();
    by_dll.sort();
    for (class, dll, count) in &by_dll {
        let entry = by_class.entry(*class).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += count;
        println!("  {:5} {dll}: {count}", class.name());
    }
    for (class, (modules, symbols)) in &by_class {
        println!("  {}: {modules} modules, {symbols} symbols", class.name());
    }
    for class in [Class::Ours, Class::Host, Class::Title, Class::Stub] {
        if !by_class.contains_key(&class) {
            println!("  {}: 0 modules, 0 symbols", class.name());
        }
    }
    println!("  note: title DLLs are mapped as real PE modules from the user's folder; no shim.");

    println!("\n== failed / needs attention ==");
    let mut items = 0usize;
    println!("  parse: ok");
    println!(
        "  binding: not attempted (riptide-loader not built; the table above is a dry-run classification)"
    );
    for module in &image.imports {
        let class = classify(&module.dll);
        if class == Class::Stub {
            println!(
                "  unresolved DLL class: {} ({} symbols)",
                module.dll,
                module.entries.len()
            );
            items += 1;
        }
        for entry in &module.entries {
            if matches!(entry.symbol, ImportSymbol::Ordinal(_)) {
                println!("  ordinal import: {}!{}", module.dll, entry.symbol);
                items += 1;
            }
        }
    }
    if image
        .tls
        .as_ref()
        .is_some_and(|tls| tls.callback_rvas.is_empty())
    {
        println!("  TLS directory present with no callbacks");
        items += 1;
    }
    if image.entry_rva != 0 && image.rva_to_file_offset(image.entry_rva).is_none() {
        println!(
            "  entry point RVA {:#x} is not backed by file data",
            image.entry_rva
        );
        items += 1;
    }
    if items == 0 {
        println!("  (none)");
    }
    println!("\nneeds attention: {items}");
    Ok(())
}
