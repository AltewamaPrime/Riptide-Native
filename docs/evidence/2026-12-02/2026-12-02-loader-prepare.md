command: cargo run --release -p riptide-loader --example prepare -- "C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe"
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, rustc 1.98.1
result: prepare() patches the title in memory: DLL flag set, entry RVA 0, imports 0, FORCE_INTEGRITY clear, TLS callback pointer 0; 10 sections and 120,181,760 bytes unchanged. BLAKE3 identity b99f876b74d4a77f... (the trace's title_sha256 e95020... is the SHA-256 of the same file). No map, bind or launch.

```text
== output ==
file: C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe
original_blake3: b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93
patched_name: riptide-image-b99f876b74d4a77f.dll
bytes: 120181760
sections: 10
dll: true
entry_rva: 0x0
imports: 0
delay_imports: 0
force_integrity: false
tls_callbacks_va: 0
```

== note ==
This is the prepare half of N0. It does not write the patched image to the repository, does not open a process, and does not bind imports. The patched copy is what riptide-loader will map next. The earlier Windows-only TLS-slot test was not ported because it needs the loader's map step; the pure prepare tests are 3/3.
