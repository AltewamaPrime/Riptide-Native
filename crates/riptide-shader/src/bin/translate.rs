//! Translate one console container to the PC DXIL container.
//!
//! Usage: `riptide-shader <container> <out.dxbc>`
//!
//! Prints the binding summary the pack entry records. A malformed or
//! unsupported program exits non-zero with the named `ShaderError`; it never
//! writes a partial or approximated module.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: riptide-shader <container> <out.dxbc>");
        std::process::exit(2);
    };
    let input = PathBuf::from(input);
    let output = PathBuf::from(output);
    let container = match std::fs::read(&input) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("TRANSLATE-READ {}: {error}", input.display());
            std::process::exit(2);
        }
    };
    match riptide_shader::emit::translate(&container) {
        Ok(host) => {
            if let Err(error) = std::fs::write(&output, &host.dxil) {
                eprintln!("TRANSLATE-WRITE {}: {error}", output.display());
                std::process::exit(2);
            }
            println!(
                "TRANSLATE ok stage={:?} dxil={} user_data_dwords={} user_data={} cbvs={:?} srvs={:?} uavs={:?} samplers={} static_samplers={} indexed_views={}",
                host.stage,
                host.dxil.len(),
                host.user_data_dwords(),
                host.user_data.len(),
                host.root_cbvs,
                host.root_srvs,
                host.root_uavs,
                host.samplers.len(),
                host.static_samplers.len(),
                host.root_indexed_views.len(),
            );
        }
        Err(error) => {
            eprintln!("TRANSLATE-ERROR {error}");
            std::process::exit(1);
        }
    }
}
