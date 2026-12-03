command: cargo test --locked -p riptide-pack --example lookup && cargo build --locked -p riptide-pack --example lookup && ./target/debug/examples/lookup /tmp/nonexistent.hsh VS "$KEY"
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; no pack file needed for the key check
result: 3 example tests pass; a 64-byte non-ASCII key exits 1 with `key must be 64 hexadecimal characters` instead of panicking at a UTF-8 boundary.

# lookup strict hex key (#405)

`decode_key` now requires 64 ASCII bytes before slicing and uses `str::get` for each pair. Non-ASCII, wrong-length, and non-hex keys return `None`, and the example prints its usage error instead of panicking.

```text
cargo test -p riptide-pack --example lookup
3 passed; 0 failed
cargo build -p riptide-pack --example lookup
Finished

KEY=$(python3 -c 'print("aé"+"a"*61, end="")')
./target/debug/examples/lookup /tmp/nonexistent.hsh VS "$KEY"
key must be 64 hexadecimal characters
exit=1
```
