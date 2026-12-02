use riptide_bcpack::{TABLES_SIZE, Tables, decode};

fn table_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    for m in 0..128 {
        let group = m / 16;
        for b in 0..9 {
            let frequency = if b < group + 2 {
                1u16 << (15 - group)
            } else {
                0
            };
            bytes.extend(frequency.to_le_bytes());
        }
    }
    bytes.extend((0..=255u8).map(|v| v & 0x77));
    bytes.extend(0..64u8);
    bytes.extend(0..=255u8);
    bytes.extend((0..64u8).map(|v| (v & 7) | ((v >> 3) << 4)));
    bytes.extend(0..64u8);
    bytes.extend([0x46, 0, 0x4c, 0]);
    bytes.resize(TABLES_SIZE, 0);
    bytes
}

#[test]
fn random_streams_never_panic() {
    let tables = Tables::parse(&table_bytes()).unwrap();
    let mut state = 0x0123_4567_89ab_cdefu64;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state
    };
    for bc in [1u8, 3, 4, 5, 6, 7] {
        let block = if bc == 1 || bc == 4 { 8 } else { 16 };
        for _ in 0..256 {
            let len = (next() as usize) % 4097;
            let mut src = vec![0u8; len];
            for b in &mut src {
                *b = next() as u8;
            }
            let blocks = (next() as usize) % 16;
            let mut dst = vec![0u8; blocks * block];
            let _ = decode(bc, &src, &mut dst, &tables);
        }
    }
}
