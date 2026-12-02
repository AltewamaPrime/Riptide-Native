//! Validate one `ExecuteIndirect` request and hand it to a host trait.
//!
//! The argument records are decoded only to prove the request is well formed; a real
//! host list reads the count/arguments from the buffers. A fake list captures the exact
//! call for tests. Nothing here submits, records or touches a device.

use crate::indirect::{IndirectError, Signature, decode};

/// A byte range inside a host buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffer<'a> {
    pub bytes: &'a [u8],
    /// Byte offset of the first argument/count inside `bytes`.
    pub offset: u64,
}

/// The validated request passed to a host list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndirectCall<'a> {
    pub signature: Signature,
    /// The D3D12 `MaxCommandCount`.
    pub max_count: u32,
    pub arguments: Buffer<'a>,
    /// The count read from `count_buffer`, if present.
    pub count: Option<u32>,
    pub count_buffer: Option<Buffer<'a>>,
}

/// A host list that can execute an indirect call. The call is already validated.
pub trait HostList {
    type Error: std::error::Error;

    fn execute_indirect(&mut self, call: &IndirectCall<'_>) -> Result<(), Self::Error>;
}

/// Why an indirect request was not handed to the host.
#[derive(Debug, thiserror::Error)]
pub enum ExecuteError<E: std::error::Error> {
    #[error(transparent)]
    Indirect(#[from] IndirectError),
    #[error("MaxCommandCount must be greater than zero")]
    MaxCountZero,
    #[error("argument offset {offset} is past the {have}-byte buffer")]
    ArgumentOffsetPastEnd { offset: u64, have: usize },
    #[error("count buffer offset {offset} is not four-byte aligned")]
    CountMisaligned { offset: u64 },
    #[error("count buffer needs four bytes at offset {offset}, but has {have}")]
    CountTruncated { offset: u64, have: usize },
    #[error("count {count} exceeds MaxCommandCount {max}")]
    CountAboveMax { count: u32, max: u32 },
    #[error("host ExecuteIndirect failed: {0}")]
    Host(#[source] E),
}

/// Validate the signature, offsets, buffers and count, then call `host` once.
///
/// A missing count buffer uses `max_count` as the command count. A count buffer is read
/// little-endian and must not exceed `max_count`. The argument records are decoded to
/// prove the required span fits; any failure makes no host call.
pub fn execute_indirect<H: HostList>(
    host: &mut H,
    signature: Signature,
    max_count: u32,
    arguments: Buffer<'_>,
    count_buffer: Option<Buffer<'_>>,
) -> Result<(), ExecuteError<H::Error>> {
    if max_count == 0 {
        return Err(ExecuteError::MaxCountZero);
    }
    if arguments.offset > arguments.bytes.len() as u64 {
        return Err(ExecuteError::ArgumentOffsetPastEnd {
            offset: arguments.offset,
            have: arguments.bytes.len(),
        });
    }

    let (count, count_buffer) = match count_buffer {
        Some(buffer) => {
            if !buffer.offset.is_multiple_of(4) {
                return Err(ExecuteError::CountMisaligned {
                    offset: buffer.offset,
                });
            }
            let end = buffer
                .offset
                .checked_add(4)
                .filter(|&end| end <= buffer.bytes.len() as u64)
                .ok_or(ExecuteError::CountTruncated {
                    offset: buffer.offset,
                    have: buffer.bytes.len(),
                })?;
            let count = u32::from_le_bytes(
                buffer.bytes[buffer.offset as usize..end as usize]
                    .try_into()
                    .expect("the four-byte count range was checked"),
            );
            if count > max_count {
                return Err(ExecuteError::CountAboveMax {
                    count,
                    max: max_count,
                });
            }
            (Some(count), Some(buffer))
        }
        None => (None, None),
    };

    // Decode before the host call: this validates the stride, offsets, count-buffer
    // alignment and the argument span. The records themselves are not used here.
    let _ = decode(
        signature,
        arguments.bytes,
        arguments.offset,
        max_count,
        count,
        count_buffer.map(|buffer| buffer.offset),
    )?;

    host.execute_indirect(&IndirectCall {
        signature,
        max_count,
        arguments,
        count,
        count_buffer,
    })
    .map_err(ExecuteError::Host)
}
