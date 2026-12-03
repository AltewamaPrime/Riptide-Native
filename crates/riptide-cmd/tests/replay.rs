use riptide_cmd::{Call, CommandList, DrawIndexed, Entry, ParseError, RecordingSink, replay};
use riptide_pack::{PackBuilder, PackReader, PipelineKey, Stage};
use riptide_render::barrier::{
    Barrier, ResourceStates, StateTracker, TrackerMode, TransitionFlags,
};

fn pack_key() -> (Vec<u8>, PipelineKey) {
    let mut builder = PackBuilder::default();
    let key = builder
        .add(Stage::Vs, b"vertex source", b"", b"DXIL".to_vec())
        .unwrap();
    (builder.build().unwrap().0, key)
}

fn draw(id: u64, key: PipelineKey) -> Entry {
    Entry::DrawIndexed {
        id,
        args: DrawIndexed {
            index_count: 3,
            instance_count: 1,
            start_index: 4,
            base_vertex: -2,
            start_instance: 0,
        },
        key,
    }
}

#[test]
fn valid_ir_replays_in_order_with_stable_ids() {
    let (bytes, key) = pack_key();
    let mut pack = PackReader::open(bytes).unwrap();
    let list = CommandList::new(
        99,
        vec![
            Entry::Use {
                id: 1,
                resource: 7,
                subresource: 0,
                required_state: ResourceStates::PIXEL_SHADER_RESOURCE,
            },
            draw(2, key),
        ],
    )
    .unwrap();
    let mut tracker = StateTracker::new(TrackerMode::Auto);
    tracker
        .register(7, 1, ResourceStates::RENDER_TARGET)
        .unwrap();
    let mut sink = RecordingSink::default();
    replay(&list, &mut tracker, &mut pack, &mut sink).unwrap();
    assert_eq!(
        sink.calls,
        vec![
            Call::Barrier(Barrier::Transition {
                resource: 7,
                subresource: 0,
                before: ResourceStates::RENDER_TARGET,
                after: ResourceStates::PIXEL_SHADER_RESOURCE,
                flags: TransitionFlags::None,
            }),
            Call::UseResource {
                id: 1,
                resource: 7,
                state: ResourceStates::PIXEL_SHADER_RESOURCE,
            },
            Call::DrawIndexed {
                id: 2,
                args: DrawIndexed {
                    index_count: 3,
                    instance_count: 1,
                    start_index: 4,
                    base_vertex: -2,
                    start_instance: 0,
                },
                key,
            },
            Call::Submit(99),
        ]
    );
}

#[test]
fn duplicate_ids_are_rejected_by_name() {
    let (_, key) = pack_key();
    let error = CommandList::new(1, vec![draw(4, key), draw(4, key)]).unwrap_err();
    assert_eq!(error, ParseError::DuplicateId(4));
}

#[test]
fn truncated_ir_is_rejected_by_name() {
    let (_, key) = pack_key();
    let list = CommandList::new(1, vec![draw(4, key)]).unwrap();
    let bytes = list.to_bytes().unwrap();
    assert!(matches!(
        CommandList::parse(&bytes[..bytes.len() - 1]),
        Err(ParseError::BadLength(_) | ParseError::Truncated)
    ));
}

#[test]
fn missing_pack_key_makes_no_host_calls() {
    let (_, key) = pack_key();
    let (bytes, _) = PackBuilder::default().build().unwrap();
    let mut pack = PackReader::open(bytes).unwrap();
    let list = CommandList::new(1, vec![draw(4, key)]).unwrap();
    let mut tracker = StateTracker::new(TrackerMode::Auto);
    let mut sink = RecordingSink::default();
    assert!(replay(&list, &mut tracker, &mut pack, &mut sink).is_err());
    assert!(sink.calls.is_empty());
}

#[test]
fn canonical_bytes_round_trip() {
    let (_, key) = pack_key();
    let list = CommandList::new(7, vec![draw(4, key)]).unwrap();
    let bytes = list.to_bytes().unwrap();
    assert_eq!(CommandList::parse(&bytes).unwrap(), list);
}
