command: cargo test --locked -p riptide-shader -p riptide-render --lib
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; synthetic RTHS/roots; no GPU
result: riptide-shader 183 passed, 2 ignored; roots tests pass. RTHS decode rejects user-data index u32::MAX with PackError::UserDataIndexTooLarge; user_data_dwords saturates at 64 and map_user_data returns RootMapError::OutOfRange.

# Shader user-data index cap (#590)

`MAX_USER_DATA_DWORDS = 64` is enforced by RTHS decoding. `HostShader::user_data_dwords` uses saturating arithmetic and caps at 64; `map_user_data` rejects an index outside the capped buffer with `OutOfRange` instead of overflowing or panicking.
