//! Opts the `run` example into a locally deployed Agility SDK when
//! `RIPTIDE_AGILITY_SDK` is set at build time. The D3D12 loader reads
//! `D3D12SDKVersion`/`D3D12SDKPath` from the executable; without the exports
//! the system D3D12Core is used. Nothing is committed: the SDK DLLs live next
//! to the runner, outside the repository.

fn main() {
    println!("cargo::rerun-if-env-changed=RIPTIDE_AGILITY_SDK");
    if std::env::var_os("RIPTIDE_AGILITY_SDK").is_some() {
        println!("cargo::rustc-link-arg-examples=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo::rustc-link-arg-examples=/EXPORT:D3D12SDKPath,DATA");
    }
}
