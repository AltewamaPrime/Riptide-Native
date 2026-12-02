use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use riptide_dump::Dump;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after the epoch")
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("riptide-dump-scan-{}-{unique}", std::process::id()));
        fs::create_dir_all(&path).expect("create the temporary capture");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(bytes: &mut [u8; 64], index: usize, value: u32) {
    bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
}

/// A minimal header that passes `StructureHeader::parse`: version 6, one
/// element, five nodes total, element area at 64 and box area at 192.
fn valid_header() -> [u8; 64] {
    let mut bytes = [0u8; 64];
    put(&mut bytes, 0, 6);
    put(&mut bytes, 1, 4);
    put(&mut bytes, 3, 1);
    put(&mut bytes, 10, 192);
    put(&mut bytes, 12, 4);
    put(&mut bytes, 13, 64);
    put(&mut bytes, 14, 0);
    bytes
}

#[test]
fn scan_finds_one_aligned_header_and_counts_every_window() {
    let dir = TempDir::new();
    fs::write(dir.path().join("pages.txt"), b"").expect("empty page directory");

    let mut arena = vec![0u8; 0x200];
    arena[0x40..0x80].copy_from_slice(&valid_header());
    fs::write(dir.path().join("arena-0.bin"), &arena).expect("write the arena");

    let dump = Dump::open(dir.path()).expect("open the capture");
    let scan = dump.scan().expect("scan the arena");

    assert_eq!(scan.candidates, 8, "0x200 bytes is eight aligned windows");
    assert_eq!(scan.entries.len(), 1);
    let entry = &scan.entries[0];
    assert_eq!(entry.arena, 0);
    assert_eq!(entry.offset, 0x40);
    assert_eq!(entry.header.version, 6);
    assert_eq!(entry.header.elements, 1);
}
