//! A deterministic parser robustness check: arbitrary bytes must return a result, not panic.

use riptide_dxil::parse;

#[test]
fn random_bitcode_with_the_magic_never_panics() {
    let mut state = 0x0123_4567_89ab_cdefu64;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state
    };

    for _ in 0..1024 {
        let len = 16 + (next() as usize) % 257;
        let mut bytes = vec![0u8; len];
        for byte in &mut bytes {
            *byte = next() as u8;
        }
        bytes[0..4].copy_from_slice(b"BC\xc0\xde");
        let _ = parse(&bytes);
    }
}
