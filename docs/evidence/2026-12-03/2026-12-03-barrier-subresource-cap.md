command: cargo test --locked -p riptide-render --test barrier
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; no GPU
result: 15 barrier tests pass. `register(7, u32::MAX, COMMON)` returns `BarrierError::TooManySubresources`, and the same resource can be registered afterwards, proving the tracker was unchanged.

# Barrier tracker subresource cap (#592)

Added `MAX_SUBRESOURCES = 1 << 20` and `BarrierError::TooManySubresources`. `StateTracker::register` checks the cap before allocating the per-subresource state vector. The regression test rejects `u32::MAX` and then successfully registers the same resource with one subresource.
