use riptide_dxbc::{Container, ErrorKind, ParseError, ReplaceError};

const DXIL: usize = 60;
const BITCODE: usize = 172;
const XBOP: usize = 180;
const END: usize = 196;

fn word(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn console_fixture() -> Vec<u8> {
    let mut bytes = vec![0; END];
    bytes[0..4].copy_from_slice(b"DXBC");
    bytes[4..20].fill(0x5a);
    word(&mut bytes, 20, 1);
    word(&mut bytes, 24, END as u32);
    word(&mut bytes, 28, 2);
    word(&mut bytes, 32, 40);
    word(&mut bytes, 36, 52);
    bytes[40..44].copy_from_slice(b"SFI0");
    word(&mut bytes, 44, 4);
    bytes[48..52].copy_from_slice(b"demo");
    bytes[52..56].copy_from_slice(b"DXIL");
    word(&mut bytes, 56, 136);
    word(&mut bytes, DXIL, 0x0005_0065);
    word(&mut bytes, DXIL + 4, 34);
    bytes[DXIL + 8..DXIL + 12].copy_from_slice(b"DXIL");
    word(&mut bytes, DXIL + 12, 0x105);
    word(&mut bytes, DXIL + 16, 0x68);
    word(&mut bytes, DXIL + 20, 8);
    bytes[DXIL + 24..DXIL + 28].copy_from_slice(b"XDAT");
    word(&mut bytes, DXIL + 28, 3);
    word(&mut bytes, DXIL + 32, 0x24);
    // Program/bitcode alias, compiler options, and an opaque native record.
    for (i, (kind, start, size)) in [(0x07, 0, 120), (0x0a, 120, 8), (0x0d, 128, 8)]
        .into_iter()
        .enumerate()
    {
        let at = DXIL + 36 + i * 12;
        word(&mut bytes, at, kind);
        word(&mut bytes, at + 4, start);
        word(&mut bytes, at + 8, size);
    }
    bytes[BITCODE..XBOP].copy_from_slice(b"BC\xc0\xdeTEST");
    bytes[XBOP..188].copy_from_slice(b"xbopdemo");
    bytes[188..END].copy_from_slice(b"XBCHdemo");
    bytes
}

#[test]
fn round_trip_preserves_the_declared_bytes_including_gaps() {
    let mut bytes = console_fixture();
    bytes.splice(52..52, *b"GAP!");
    word(&mut bytes, 32, 56); // Unsorted part table.
    word(&mut bytes, 36, 40);
    word(&mut bytes, 24, END as u32 + 4);
    bytes.extend_from_slice(b"not part of the container");

    let parsed = Container::parse(&bytes).unwrap();
    assert_eq!(parsed.to_bytes(), bytes[..END + 4]);
}

#[test]
fn replacing_dxil_preserves_other_bytes_and_relocates_later_parts() {
    let mut original = console_fixture();
    original[40..].rotate_left(12); // Move SFI0 to the end, after DXIL.
    original.splice(184..184, *b"GAP!");
    word(&mut original, 24, 200);
    word(&mut original, 32, 188); // SFI0, first in the table but last in the body.
    word(&mut original, 36, 40);
    let template = Container::parse(&original).unwrap();

    let mut pc_program = original[48..72].to_vec();
    word(&mut pc_program, 4, 8);
    word(&mut pc_program, 16, 16);
    pc_program.extend_from_slice(b"BC\xc0\xdeHOST");
    let output = template.replace_part(*b"DXIL", &pc_program).unwrap();
    let repacked = Container::parse(&output).unwrap();
    assert_eq!(&output[72..80], b"BC\xc0\xdeHOST");
    assert_eq!(repacked.bitcode_range, 72..80);
    assert_eq!(&output[80..], &original[184..]);
    assert_eq!(&output[32..40], &[84, 0, 0, 0, 40, 0, 0, 0]);
    assert_eq!(&output[20..24], &original[20..24]);
    assert_eq!(&output[24..28], &96u32.to_le_bytes());
    assert_eq!(&output[28..32], &original[28..32]);
    assert_ne!(repacked.digest, template.digest);
    assert_eq!(repacked.verify_checksum(), Ok(()));
    assert_eq!(template.to_bytes(), original);
}

#[test]
fn replacing_an_unknown_part_returns_its_fourcc() {
    let original = console_fixture();
    let template = Container::parse(&original).unwrap();
    assert_eq!(
        template.replace_part(*b"WHAT", &[]),
        Err(ReplaceError::UnknownPart(*b"WHAT"))
    );
}

const CONSOLE_112_END: usize = 220;

/// The console layout: a 112-byte program/XDAT header, an 8-byte wrapper, the
/// bitcode, and the `xbop` record. The program record starts at the XDAT table
/// end and ends at the bitcode end; `parse` rejects it, `parse_console`
/// accepts it. No title data: every payload is synthetic.
fn console_112_fixture() -> Vec<u8> {
    let bitcode = b"BC\xc0\xdeTEST";
    let mut bytes = vec![0; CONSOLE_112_END];
    bytes[0..4].copy_from_slice(b"DXBC");
    bytes[4..20].fill(0x5a);
    word(&mut bytes, 20, 1);
    word(&mut bytes, 24, CONSOLE_112_END as u32);
    word(&mut bytes, 28, 2);
    word(&mut bytes, 32, 40);
    word(&mut bytes, 36, 52);
    bytes[40..44].copy_from_slice(b"SFI0");
    word(&mut bytes, 44, 4);
    bytes[48..52].copy_from_slice(b"demo");
    bytes[52..56].copy_from_slice(b"DXIL");
    word(&mut bytes, 56, 160);
    let base = DXIL;
    word(&mut bytes, base, 0x0005_0065);
    word(&mut bytes, base + 4, 40); // 160-byte part payload
    bytes[base + 8..base + 12].copy_from_slice(b"DXIL");
    word(&mut bytes, base + 12, 0x105);
    word(&mut bytes, base + 16, 0x70); // 112: wrapper and bitcode start
    word(&mut bytes, base + 20, bitcode.len() as u32);
    bytes[base + 24..base + 28].copy_from_slice(b"XDAT");
    word(&mut bytes, base + 28, 5);
    word(&mut bytes, base + 32, 0x24);
    for (i, (kind, offset, size)) in [
        (0x07u32, 96u32, 32u32),
        (0x0a, 128, 8),
        (0x0d, 136, 8),
        (0x0d, 144, 8),
        (0x0d, 152, 8),
    ]
    .into_iter()
    .enumerate()
    {
        let at = base + 36 + i * 12;
        word(&mut bytes, at, kind);
        word(&mut bytes, at + 4, offset);
        word(&mut bytes, at + 8, size);
    }
    word(&mut bytes, base + 112, 0x10);
    word(&mut bytes, base + 116, bitcode.len() as u32);
    bytes[base + 120..base + 128].copy_from_slice(bitcode);
    bytes[base + 128..base + 136].copy_from_slice(b"xbopdemo");
    bytes[base + 136..base + 144].copy_from_slice(b"tail0001");
    bytes[base + 144..base + 152].copy_from_slice(b"tail0002");
    bytes[base + 152..base + 160].copy_from_slice(b"tail0003");
    bytes
}

#[test]
fn strict_parse_rejects_the_console_program_record() {
    expect_error(
        &console_112_fixture(),
        ErrorKind::XdatEntryOverlap,
        DXIL + 40,
    );
}

#[test]
fn parse_console_accepts_the_112_byte_layout() {
    let bytes = console_112_fixture();
    let parsed = Container::parse_console(&bytes).unwrap();
    assert_eq!(parsed.bitcode_range, DXIL + 120..DXIL + 128);
    assert_eq!(parsed.xbop, Some(DXIL + 128..DXIL + 136));
    let xdat = parsed.xdat.unwrap();
    assert_eq!(xdat.prefix_range, DXIL + 24..DXIL + 120);
    assert_eq!(xdat.entries[0].data_range, DXIL + 96..DXIL + 128);
}

#[test]
fn replacing_dxil_on_the_console_layout_keeps_other_parts_and_refreshes_the_digest() {
    let original = console_112_fixture();
    let parsed = Container::parse_console(&original).unwrap();
    let mut program = original[DXIL..DXIL + 24].to_vec();
    word(&mut program, 4, 8); // 24-byte header + 8-byte bitcode = 8 words
    word(&mut program, 16, 0x10);
    program.extend_from_slice(b"BC\xc0\xdeHOST");
    let output = parsed.replace_part(*b"DXIL", &program).unwrap();
    assert_eq!(&output[40..52], &original[40..52]);
    let repacked = Container::parse(&output).unwrap();
    assert_eq!(repacked.bitcode_range, DXIL + 24..DXIL + 32);
    assert_eq!(repacked.verify_checksum(), Ok(()));
    assert_ne!(repacked.digest, [0x5a; 16]);
}

#[test]
fn parses_console_layout_with_bounded_compiler_options() {
    let bytes = console_fixture();
    let parsed = Container::parse(&bytes).unwrap();
    assert_eq!(parsed.digest, [0x5a; 16]);
    assert_eq!(parsed.size, 196);
    assert_eq!(parsed.version, (1, 0));
    assert_eq!(parsed.program_version, 0x0005_0065);
    assert_eq!(parsed.dxil_version, 0x105);
    assert_eq!(parsed.parts.len(), 2);
    assert_eq!(parsed.parts[0].fourcc, *b"SFI0");
    assert_eq!(parsed.parts[0].data_range, 48..52);
    assert_eq!(parsed.parts[1].fourcc, *b"DXIL");
    assert_eq!(parsed.parts[1].data_range, 60..196);
    assert_eq!(parsed.bitcode_range, 172..180);
    let xdat = parsed.xdat.unwrap();
    assert_eq!(xdat.prefix_range, 84..172);
    assert_eq!(xdat.header_word, 0x24);
    assert_eq!(
        xdat.entries
            .iter()
            .map(|entry| (entry.kind, entry.data_range.clone()))
            .collect::<Vec<_>>(),
        [(7, 60..180), (0x0a, 180..188), (0x0d, 188..196)]
    );
    assert_eq!(parsed.xbop, Some(180..188));
}

fn expect_error(bytes: &[u8], kind: ErrorKind, offset: usize) {
    assert_eq!(
        Container::parse(bytes).unwrap_err(),
        ParseError { kind, offset }
    );
}

#[test]
fn rejects_overlapping_parts_even_with_unsorted_table() {
    let mut bytes = console_fixture();
    word(&mut bytes, 32, 52);
    word(&mut bytes, 36, 40);
    let parsed = Container::parse(&bytes).unwrap();
    assert_eq!(parsed.parts[0].fourcc, *b"DXIL");
    assert_eq!(parsed.parts[1].fourcc, *b"SFI0");

    word(&mut bytes, 44, 5); // SFI0 now extends into the DXIL header.
    expect_error(&bytes, ErrorKind::PartOverlap, 32);
}

#[test]
fn validates_headers_and_offset_fields() {
    use ErrorKind::*;
    let original = console_fixture();
    expect_error(&original[..6], Truncated, 6);
    for (at, value, kind, error_at) in [
        (0, 0, ContainerMagic, 0),
        (24, 31, ContainerSize, 24),
        (24, 197, ContainerSize, 24),
        (28, u32::MAX, PartCount, 28),
        (32, 36, PartOffset, 32),
        (36, u32::MAX, PartOffset, 36),
        (44, u32::MAX, PartSize, 44),
        (52, 0, MissingDxil, 28),
        (56, 23, Truncated, DXIL + 23),
        (DXIL + 4, 5, ProgramSize, DXIL + 4),
        (DXIL + 4, 29, BitcodeSize, DXIL + 20),
        (DXIL + 4, 32, XdatEntrySize, DXIL + 68),
        (DXIL + 4, u32::MAX, ProgramSize, DXIL + 4),
        (DXIL + 8, 0, ProgramMagic, DXIL + 8),
        (DXIL + 16, 15, BitcodeOffset, DXIL + 16),
        (DXIL + 16, u32::MAX, BitcodeOffset, DXIL + 16),
        (DXIL + 20, 3, BitcodeSize, DXIL + 20),
        (DXIL + 20, u32::MAX, BitcodeSize, DXIL + 20),
        (BITCODE, 0, BitcodeMagic, BITCODE),
        (DXIL + 24, 0, XdatMagic, DXIL + 24),
        (DXIL + 28, 8, XdatCount, DXIL + 28),
        (DXIL + 40, u32::MAX, XdatEntryOffset, DXIL + 40),
        (DXIL + 44, u32::MAX, XdatEntrySize, DXIL + 44),
        (DXIL + 52, 119, XbopOffset, DXIL + 52),
        (DXIL + 56, 3, XbopSize, DXIL + 56),
        (XBOP, 0, XbopMagic, XBOP),
    ] {
        let mut bytes = original.clone();
        word(&mut bytes, at, value);
        expect_error(&bytes, kind, error_at);
    }
}

#[test]
fn rejects_empty_and_truncated_part_tables() {
    let mut bytes = console_fixture();
    word(&mut bytes, 24, 32);
    for count in [0, 1] {
        word(&mut bytes, 28, count);
        expect_error(&bytes, ErrorKind::PartCount, 28);
    }
}

#[test]
fn requires_unique_dxil_and_rejects_shared_part_offsets() {
    let mut bytes = console_fixture();
    word(&mut bytes, 32, 52);
    expect_error(&bytes, ErrorKind::PartOverlap, 36);

    let mut bytes = console_fixture();
    bytes[40..44].copy_from_slice(b"DXIL");
    expect_error(&bytes, ErrorKind::DuplicateDxil, 52);
}

#[test]
fn rejects_overlapping_xdat_records() {
    let mut bytes = console_fixture();
    word(&mut bytes, DXIL + 64, 124);
    expect_error(&bytes, ErrorKind::XdatEntryOverlap, DXIL + 64);

    let mut bytes = console_fixture();
    word(&mut bytes, DXIL + 64, 30); // Inside the prefix directory.
    expect_error(&bytes, ErrorKind::XdatEntryOverlap, DXIL + 64);

    let mut bytes = console_fixture();
    word(&mut bytes, DXIL + 60, 0x0a);
    expect_error(&bytes, ErrorKind::DuplicateXbop, DXIL + 60);
}

#[test]
fn ignores_unindexed_xbop_and_accepts_pc_dxil() {
    let mut bytes = console_fixture();
    word(&mut bytes, DXIL + 48, 0x1234); // A marker in an unknown record is not xbop.
    assert_eq!(Container::parse(&bytes).unwrap().xbop, None);

    word(&mut bytes, DXIL + 4, 8);
    word(&mut bytes, DXIL + 16, 16);
    bytes[DXIL + 24..DXIL + 32].copy_from_slice(b"BC\xc0\xdeTEST");
    bytes.extend_from_slice(b"extra"); // Bytes beyond the DXBC declared size.
    let parsed = Container::parse(&bytes).unwrap();
    assert_eq!(parsed.size, END);
    assert_eq!(parsed.bitcode_range, 84..92);
    assert!(parsed.xdat.is_none());
    assert!(parsed.xbop.is_none());
}

#[test]
fn handles_truncation_and_random_inputs_without_panicking() {
    let original = console_fixture();
    for end in 0..original.len() {
        let error = Container::parse(&original[..end]).unwrap_err();
        assert!(error.offset <= end);
    }

    let mut rng = 1u32;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng
    };
    for trial in 0..8192 {
        let mut bytes = if trial % 2 == 0 {
            (0..trial % 257).map(|_| next() as u8).collect()
        } else {
            let mut bytes = original.clone();
            let at = next() as usize % (bytes.len() - 3);
            word(&mut bytes, at, next());
            bytes
        };
        if trial % 4 == 0 && bytes.len() >= 4 {
            bytes[..4].copy_from_slice(b"DXBC");
        }
        match Container::parse(&bytes) {
            Ok(parsed) => {
                assert!(parsed.size <= bytes.len());
                assert_eq!(&bytes[parsed.bitcode_range][..4], b"BC\xc0\xde");
                assert!(parsed.parts.iter().all(|p| p.data_range.end <= parsed.size));
                if let Some(xbop) = parsed.xbop {
                    assert_eq!(&bytes[xbop][..4], b"xbop");
                }
            }
            Err(error) => assert!(error.offset <= bytes.len()),
        }
    }
}
