use riptide_pack::{PackReader, PipelineKey, Stage};

#[test]
fn thousand_entry_reader_hashes_each_blob_once() {
    let mut builder = riptide_pack::PackBuilder::default();
    let mut keys = Vec::new();
    for index in 0..1_000_u32 {
        let source = index.to_le_bytes();
        let blob = vec![index as u8; 16];
        keys.push(
            builder
                .add(Stage::Cs, &source, b"", blob)
                .expect("add thousand-entry input"),
        );
    }
    let (bytes, _) = builder.build().expect("build thousand-entry pack");
    let mut reader = PackReader::open(bytes).expect("open thousand-entry pack");
    for _ in 0..10 {
        for key in &keys {
            reader.lookup(key).expect("lookup every entry");
        }
    }
    assert_eq!(reader.blob_hashes(), 1_000);
    assert_eq!(reader.coverage().get(Stage::Cs).hits, 10_000);
    println!(
        "lookups=10000 blob_hashes={} entries={}",
        reader.blob_hashes(),
        reader.entries().count()
    );
}

#[test]
fn an_empty_reader_answers_a_named_miss() {
    let (bytes, _) = riptide_pack::PackBuilder::default().build().unwrap();
    let mut reader = PackReader::open(bytes).unwrap();
    let key = PipelineKey::derive(Stage::Cs, b"absent", b"");
    assert_eq!(
        reader.lookup(&key),
        Err(riptide_pack::PackLookupError::Miss(
            riptide_pack::PackMiss {
                key: key.hash,
                stage: Stage::Cs,
            }
        ))
    );
    assert_eq!(reader.coverage().get(Stage::Cs).misses, 1);
}
