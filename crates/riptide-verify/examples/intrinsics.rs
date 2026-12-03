use std::{env, path::Path, process::ExitCode};

use riptide_verify::intrinsics;

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: intrinsics <dir> [--json]");
        return ExitCode::from(2);
    };
    let json = match args.next().as_deref() {
        None => false,
        Some("--json") if args.next().is_none() => true,
        _ => {
            eprintln!("usage: intrinsics <dir> [--json]");
            return ExitCode::from(2);
        }
    };
    let inventory = match intrinsics::scan(Path::new(&path)) {
        Ok(inventory) => inventory,
        Err(error) => {
            eprintln!("intrinsics: {error}");
            return ExitCode::from(2);
        }
    };
    if json {
        print!("{}", inventory.to_json());
    } else {
        print!("{}", inventory.to_tsv());
    }
    ExitCode::SUCCESS
}
