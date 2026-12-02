//! A deterministic parser robustness check: arbitrary bytes must return a result, not panic.

use riptide_dxbc::Container;

#[test]
fn random_bytes_with_the_magic_do_not_panic() {
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state
    };

    for case in 0..1024 {
        let len = 32 + (next() as usize) % 225;
        let mut bytes = vec![0u8; len];
        for byte in &mut bytes {
            *byte = next() as u8;
        }
        if case % 2 == 0 {
            bytes[0..4].copy_from_slice(b"DXBC");
        }
        if case % 4 == 1 {
            bytes[24..28].copy_from_slice(&(len as u32).to_le_bytes());
        }
        let _ = Container::parse(&bytes);
    }
}
