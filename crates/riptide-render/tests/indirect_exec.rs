use std::convert::Infallible;

use riptide_render::indirect::{ArgumentKind, IndirectError, Signature};
use riptide_render::indirect_exec::{
    Buffer, ExecuteError, HostList, IndirectCall, execute_indirect,
};

#[derive(Debug, PartialEq, Eq)]
struct Captured {
    signature: Signature,
    max_count: u32,
    count: Option<u32>,
    argument_offset: u64,
    arguments: Vec<u8>,
    count_offset: Option<u64>,
    count_buffer: Option<Vec<u8>>,
}

#[derive(Default)]
struct FakeList {
    calls: Vec<Captured>,
}

impl HostList for FakeList {
    type Error = Infallible;

    fn execute_indirect(&mut self, call: &IndirectCall<'_>) -> Result<(), Self::Error> {
        self.calls.push(Captured {
            signature: call.signature,
            max_count: call.max_count,
            count: call.count,
            argument_offset: call.arguments.offset,
            arguments: call.arguments.bytes.to_vec(),
            count_offset: call.count_buffer.map(|buffer| buffer.offset),
            count_buffer: call.count_buffer.map(|buffer| buffer.bytes.to_vec()),
        });
        Ok(())
    }
}

fn signature(kind: ArgumentKind, stride: u32) -> Signature {
    Signature { kind, stride }
}

#[test]
fn draw_uses_max_count_when_there_is_no_count_buffer() {
    let args = vec![0x11; 32];
    let mut host = FakeList::default();
    execute_indirect(
        &mut host,
        signature(ArgumentKind::Draw, 16),
        2,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        None,
    )
    .unwrap();

    assert_eq!(
        host.calls,
        [Captured {
            signature: signature(ArgumentKind::Draw, 16),
            max_count: 2,
            count: None,
            argument_offset: 0,
            arguments: args,
            count_offset: None,
            count_buffer: None,
        }]
    );
}

#[test]
fn draw_indexed_reads_the_count_buffer() {
    let args = vec![0x22; 60];
    let mut count_bytes = vec![0u8; 8];
    count_bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
    let mut host = FakeList::default();
    execute_indirect(
        &mut host,
        signature(ArgumentKind::DrawIndexed, 20),
        3,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        Some(Buffer {
            bytes: &count_bytes,
            offset: 4,
        }),
    )
    .unwrap();

    assert_eq!(
        host.calls,
        [Captured {
            signature: signature(ArgumentKind::DrawIndexed, 20),
            max_count: 3,
            count: Some(2),
            argument_offset: 0,
            arguments: args,
            count_offset: Some(4),
            count_buffer: Some(count_bytes),
        }]
    );
}

#[test]
fn dispatch_and_mesh_keep_their_signature() {
    for kind in [ArgumentKind::Dispatch, ArgumentKind::DispatchMesh] {
        let args = vec![0x33; 12];
        let mut host = FakeList::default();
        execute_indirect(
            &mut host,
            signature(kind, 12),
            1,
            Buffer {
                bytes: &args,
                offset: 0,
            },
            None,
        )
        .unwrap();
        assert_eq!(host.calls[0].signature, signature(kind, 12));
        assert_eq!(host.calls[0].count, None);
    }
}

#[test]
fn zero_count_is_a_valid_host_call() {
    let args = vec![0u8; 16];
    let count_bytes = 0u32.to_le_bytes();
    let mut host = FakeList::default();
    execute_indirect(
        &mut host,
        signature(ArgumentKind::Draw, 16),
        4,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        Some(Buffer {
            bytes: &count_bytes,
            offset: 0,
        }),
    )
    .unwrap();
    assert_eq!(host.calls[0].count, Some(0));
    assert_eq!(host.calls.len(), 1);
}

#[test]
fn validation_errors_make_no_host_call() {
    let sig = signature(ArgumentKind::Draw, 16);
    let args = vec![0u8; 16];

    let mut host = FakeList::default();
    let err = execute_indirect(
        &mut host,
        sig,
        0,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        None,
    )
    .unwrap_err();
    assert!(matches!(err, ExecuteError::MaxCountZero));

    let short_count = [0u8; 3];
    let err = execute_indirect(
        &mut host,
        sig,
        1,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        Some(Buffer {
            bytes: &short_count,
            offset: 0,
        }),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecuteError::CountTruncated { offset: 0, have: 3 }
    ));

    let count_bytes = 5u32.to_le_bytes();
    let err = execute_indirect(
        &mut host,
        sig,
        2,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        Some(Buffer {
            bytes: &count_bytes,
            offset: 2,
        }),
    )
    .unwrap_err();
    assert!(matches!(err, ExecuteError::CountMisaligned { offset: 2 }));

    let err = execute_indirect(
        &mut host,
        sig,
        1,
        Buffer {
            bytes: &args,
            offset: 2,
        },
        None,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecuteError::Indirect(IndirectError::Misaligned { .. })
    ));

    let count_bytes = 5u32.to_le_bytes();
    let err = execute_indirect(
        &mut host,
        sig,
        2,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        Some(Buffer {
            bytes: &count_bytes,
            offset: 0,
        }),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecuteError::CountAboveMax { count: 5, max: 2 }
    ));

    let err = execute_indirect(
        &mut host,
        sig,
        1,
        Buffer {
            bytes: &args,
            offset: 20,
        },
        None,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecuteError::ArgumentOffsetPastEnd {
            offset: 20,
            have: 16
        }
    ));

    let short_args = vec![0u8; 8];
    let err = execute_indirect(
        &mut host,
        sig,
        1,
        Buffer {
            bytes: &short_args,
            offset: 0,
        },
        None,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecuteError::Indirect(IndirectError::Truncated { .. })
    ));

    let err = execute_indirect(
        &mut host,
        signature(ArgumentKind::Draw, 8),
        1,
        Buffer {
            bytes: &args,
            offset: 0,
        },
        None,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecuteError::Indirect(IndirectError::StrideTooSmall { .. })
    ));

    assert!(host.calls.is_empty());
}

#[test]
fn random_small_inputs_do_not_panic() {
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut random = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state
    };

    for _ in 0..256 {
        let len = (random() as usize) % 65;
        let mut arguments = vec![0u8; len];
        for byte in &mut arguments {
            *byte = random() as u8;
        }
        let kind = match random() % 4 {
            0 => ArgumentKind::Draw,
            1 => ArgumentKind::DrawIndexed,
            2 => ArgumentKind::Dispatch,
            _ => ArgumentKind::DispatchMesh,
        };
        let stride = 4 + (random() % 61) as u32;
        let max_count = (random() % 8) as u32;
        let argument_offset = (random() % 8) * 4;
        let count_bytes = if random() & 1 == 0 {
            None
        } else {
            let len = (random() as usize) % 9;
            let mut bytes = vec![0u8; len];
            for byte in &mut bytes {
                *byte = random() as u8;
            }
            Some(bytes)
        };
        let count_buffer = count_bytes.as_ref().map(|bytes| Buffer {
            bytes,
            offset: (random() % 4) * 2,
        });

        let mut host = FakeList::default();
        let _ = execute_indirect(
            &mut host,
            signature(kind, stride),
            max_count,
            Buffer {
                bytes: &arguments,
                offset: argument_offset,
            },
            count_buffer,
        );
    }
}
