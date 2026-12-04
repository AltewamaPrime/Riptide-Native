use riptide_cmd::typed::{
    Command, CopyBufferRegion, DispatchArguments, DrawKind, IndexedDraw, PipelineId, RecordedList,
    Recorder, TypedReplayError, replay,
};
use riptide_render::barrier::{Barrier, ResourceStates, TransitionFlags};

fn barrier() -> Barrier {
    Barrier::Transition {
        resource: 7,
        subresource: 0,
        before: ResourceStates::COPY_DEST,
        after: ResourceStates::RENDER_TARGET,
        flags: TransitionFlags::None,
    }
}

#[test]
fn records_and_replays_the_typed_commands_in_order() {
    let mut recorder = Recorder::new();
    let barrier_id = recorder.barrier(barrier());
    let pipeline_id = recorder.set_pipeline(PipelineId(9));
    let draw_id = recorder.draw(DrawKind::Indexed(IndexedDraw {
        index_buffer: 7,
        index_count_per_instance: 6,
        instance_count: 2,
        start_index: 3,
        base_vertex: -2,
        start_instance: 1,
    }));
    let dispatch_id = recorder.dispatch(DispatchArguments {
        thread_group_count_x: 8,
        thread_group_count_y: 4,
        thread_group_count_z: 1,
    });
    let copy_id = recorder.copy_buffer(CopyBufferRegion {
        source: 7,
        source_offset: 0,
        destination: 8,
        destination_offset: 0x100,
        byte_count: 0x200,
    });
    let list = recorder.finish();

    assert_eq!(
        [barrier_id, pipeline_id, draw_id, dispatch_id, copy_id],
        [1, 2, 3, 4, 5]
    );
    let mut replayed = Vec::new();
    replay(&list, |command| replayed.push(command)).expect("valid IDs");
    assert_eq!(replayed, list.commands());
}

#[test]
fn a_duplicate_id_is_refused_before_any_command_is_emitted() {
    let command = Command::Dispatch {
        id: 4,
        dispatch: DispatchArguments {
            thread_group_count_x: 1,
            thread_group_count_y: 1,
            thread_group_count_z: 1,
        },
    };
    let list = RecordedList::from_commands(vec![command, command]);
    let mut emitted = 0;
    let error = replay(&list, |_| emitted += 1).expect_err("duplicate ID");

    assert_eq!(error, TypedReplayError::DuplicateId { id: 4 });
    assert_eq!(emitted, 0);
}
