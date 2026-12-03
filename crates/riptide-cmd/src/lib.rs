//! A tiny native command IR and its offline replay preflight.
//!
//! The IR is one indexed-draw list: a fixed header plus fixed-size entries.
//! Replay resolves each draw's shader key through a `PackReader`, feeds the
//! resource-use events through `StateTracker`, and records the exact host-call
//! order in a sink. It is device-free and does not submit anything.

use riptide_pack::{PackLookupError, PackReader, PipelineKey, Stage};
use riptide_render::barrier::{
    Barrier, BarrierError, Event, ResourceId, ResourceStates, StateTracker,
};

const MAGIC: [u8; 4] = *b"RCMD";
const VERSION: u16 = 1;
const HEADER_LEN: usize = 24;
const ENTRY_LEN: usize = 96;
const KIND_USE: u32 = 1;
const KIND_DRAW_INDEXED: u32 = 2;
const STAGE_OFFSET: usize = 88;

/// The indexed-draw arguments carried by one IR entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawIndexed {
    pub index_count: u32,
    pub instance_count: u32,
    pub start_index: u32,
    pub base_vertex: i32,
    pub start_instance: u32,
}

/// One stable-ID command or resource-use event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Use {
        id: u64,
        resource: ResourceId,
        subresource: u32,
        required_state: ResourceStates,
    },
    DrawIndexed {
        id: u64,
        args: DrawIndexed,
        key: PipelineKey,
    },
}

/// A parsed command list. Entry IDs are unique by construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandList {
    submit_id: u64,
    entries: Vec<Entry>,
}

/// Why an IR buffer could not be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("bad command IR magic")]
    BadMagic,
    #[error("unsupported command IR version {0}")]
    UnsupportedVersion(u16),
    #[error("truncated command IR")]
    Truncated,
    #[error("duplicate command ID {0}")]
    DuplicateId(u64),
    #[error("unknown command entry kind {0}")]
    UnknownKind(u32),
    #[error("invalid shader stage {0}")]
    InvalidStage(u8),
    #[error("invalid resource state bits {0:#x}")]
    InvalidState(u32),
    #[error("command IR has {0} entries; header/entry sizes disagree")]
    BadLength(usize),
}

impl CommandList {
    /// Validate and construct a list; duplicate entry IDs are rejected.
    pub fn new(submit_id: u64, entries: Vec<Entry>) -> Result<Self, ParseError> {
        let mut seen = std::collections::HashSet::with_capacity(entries.len());
        for entry in &entries {
            let id = match entry {
                Entry::Use { id, .. } | Entry::DrawIndexed { id, .. } => *id,
            };
            if !seen.insert(id) {
                return Err(ParseError::DuplicateId(id));
            }
        }
        Ok(Self { submit_id, entries })
    }

    pub fn submit_id(&self) -> u64 {
        self.submit_id
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Parse the fixed header and entries. The declared entry count must
    /// exactly match the remaining bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, ParseError> {
        if bytes.len() < HEADER_LEN {
            return Err(ParseError::Truncated);
        }
        if bytes[..4] != MAGIC {
            return Err(ParseError::BadMagic);
        }
        let version = u16::from_le_bytes(bytes[4..6].try_into().expect("fixed version"));
        if version != VERSION {
            return Err(ParseError::UnsupportedVersion(version));
        }
        let count = u32::from_le_bytes(bytes[8..12].try_into().expect("fixed count")) as usize;
        let submit_id = u64::from_le_bytes(bytes[12..20].try_into().expect("fixed submit"));
        let expected = HEADER_LEN
            .checked_add(count.checked_mul(ENTRY_LEN).ok_or(ParseError::Truncated)?)
            .ok_or(ParseError::Truncated)?;
        if bytes.len() != expected {
            return Err(ParseError::BadLength(bytes.len()));
        }
        let mut entries = Vec::with_capacity(count);
        for index in 0..count {
            let at = HEADER_LEN + index * ENTRY_LEN;
            entries.push(parse_entry(&bytes[at..at + ENTRY_LEN])?);
        }
        Self::new(submit_id, entries)
    }

    /// Encode the exact canonical form.
    pub fn to_bytes(&self) -> Result<Vec<u8>, ParseError> {
        let count = u32::try_from(self.entries.len()).map_err(|_| ParseError::Truncated)?;
        let mut out = vec![0u8; HEADER_LEN + self.entries.len() * ENTRY_LEN];
        out[..4].copy_from_slice(&MAGIC);
        out[4..6].copy_from_slice(&VERSION.to_le_bytes());
        out[8..12].copy_from_slice(&count.to_le_bytes());
        out[12..20].copy_from_slice(&self.submit_id.to_le_bytes());
        for (index, entry) in self.entries.iter().enumerate() {
            encode_entry(
                entry,
                &mut out[HEADER_LEN + index * ENTRY_LEN..][..ENTRY_LEN],
            );
        }
        Ok(out)
    }
}

fn parse_entry(bytes: &[u8]) -> Result<Entry, ParseError> {
    let id = u64::from_le_bytes(bytes[0..8].try_into().expect("fixed id"));
    let kind = u32::from_le_bytes(bytes[8..12].try_into().expect("fixed kind"));
    match kind {
        KIND_USE => Ok(Entry::Use {
            id,
            resource: u64::from_le_bytes(bytes[16..24].try_into().expect("fixed resource")),
            subresource: u32::from_le_bytes(bytes[24..28].try_into().expect("fixed subresource")),
            required_state: ResourceStates::from_bits(u32::from_le_bytes(
                bytes[28..32].try_into().expect("fixed state"),
            ))
            .map_err(|_| {
                ParseError::InvalidState(u32::from_le_bytes(
                    bytes[28..32].try_into().expect("fixed state"),
                ))
            })?,
        }),
        KIND_DRAW_INDEXED => {
            let stage = Stage::ALL
                .get(bytes[STAGE_OFFSET] as usize)
                .copied()
                .ok_or(ParseError::InvalidStage(bytes[STAGE_OFFSET]))?;
            let hash: [u8; 32] = bytes[56..88].try_into().expect("fixed key");
            Ok(Entry::DrawIndexed {
                id,
                args: DrawIndexed {
                    index_count: u32::from_le_bytes(
                        bytes[32..36].try_into().expect("fixed index count"),
                    ),
                    instance_count: u32::from_le_bytes(
                        bytes[36..40].try_into().expect("fixed instance count"),
                    ),
                    start_index: u32::from_le_bytes(
                        bytes[40..44].try_into().expect("fixed start index"),
                    ),
                    base_vertex: i32::from_le_bytes(
                        bytes[44..48].try_into().expect("fixed base vertex"),
                    ),
                    start_instance: u32::from_le_bytes(
                        bytes[48..52].try_into().expect("fixed start instance"),
                    ),
                },
                key: PipelineKey { hash, stage },
            })
        }
        other => Err(ParseError::UnknownKind(other)),
    }
}

fn encode_entry(entry: &Entry, out: &mut [u8]) {
    match *entry {
        Entry::Use {
            id,
            resource,
            subresource,
            required_state,
        } => {
            out[..8].copy_from_slice(&id.to_le_bytes());
            out[8..12].copy_from_slice(&KIND_USE.to_le_bytes());
            out[16..24].copy_from_slice(&resource.to_le_bytes());
            out[24..28].copy_from_slice(&subresource.to_le_bytes());
            out[28..32].copy_from_slice(&required_state.bits().to_le_bytes());
        }
        Entry::DrawIndexed { id, args, key } => {
            out[..8].copy_from_slice(&id.to_le_bytes());
            out[8..12].copy_from_slice(&KIND_DRAW_INDEXED.to_le_bytes());
            out[32..36].copy_from_slice(&args.index_count.to_le_bytes());
            out[36..40].copy_from_slice(&args.instance_count.to_le_bytes());
            out[40..44].copy_from_slice(&args.start_index.to_le_bytes());
            out[44..48].copy_from_slice(&args.base_vertex.to_le_bytes());
            out[48..52].copy_from_slice(&args.start_instance.to_le_bytes());
            out[56..88].copy_from_slice(&key.hash);
            out[STAGE_OFFSET] = key.stage as u8;
        }
    }
}

/// A host list that records the replay result. The fake implementation keeps
/// the exact call order for assertions.
pub trait Sink {
    type Error: std::error::Error;

    fn barrier(&mut self, barrier: Barrier) -> Result<(), Self::Error>;
    fn use_resource(
        &mut self,
        id: u64,
        resource: ResourceId,
        state: ResourceStates,
    ) -> Result<(), Self::Error>;
    fn draw_indexed(
        &mut self,
        id: u64,
        args: DrawIndexed,
        key: PipelineKey,
    ) -> Result<(), Self::Error>;
    fn submit(&mut self, id: u64) -> Result<(), Self::Error>;
}

/// One recorded host call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Barrier(Barrier),
    UseResource {
        id: u64,
        resource: ResourceId,
        state: ResourceStates,
    },
    DrawIndexed {
        id: u64,
        args: DrawIndexed,
        key: PipelineKey,
    },
    Submit(u64),
}

/// A fake host list that records calls in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingSink {
    pub calls: Vec<Call>,
}

impl Sink for RecordingSink {
    type Error = std::convert::Infallible;

    fn barrier(&mut self, barrier: Barrier) -> Result<(), Self::Error> {
        self.calls.push(Call::Barrier(barrier));
        Ok(())
    }

    fn use_resource(
        &mut self,
        id: u64,
        resource: ResourceId,
        state: ResourceStates,
    ) -> Result<(), Self::Error> {
        self.calls.push(Call::UseResource {
            id,
            resource,
            state,
        });
        Ok(())
    }

    fn draw_indexed(
        &mut self,
        id: u64,
        args: DrawIndexed,
        key: PipelineKey,
    ) -> Result<(), Self::Error> {
        self.calls.push(Call::DrawIndexed { id, args, key });
        Ok(())
    }

    fn submit(&mut self, id: u64) -> Result<(), Self::Error> {
        self.calls.push(Call::Submit(id));
        Ok(())
    }
}

/// Why a command list could not be replayed. Parse/pack/barrier failures make
/// no sink call for the failing entry.
#[derive(Debug, thiserror::Error)]
pub enum ReplayError<E: std::error::Error + 'static> {
    #[error("command IR: {0}")]
    Parse(#[from] ParseError),
    #[error("pack preflight: {0}")]
    Pack(#[from] PackLookupError),
    #[error("barrier preflight: {0}")]
    Barrier(#[from] BarrierError),
    #[error("host sink: {0}")]
    Sink(#[source] E),
}

/// Replay in entry order: resolve every draw key through the pack first, then
/// run each resource use through `StateTracker`, emitting barriers before the
/// use, and finally submit the stable list ID.
pub fn replay<S: Sink>(
    list: &CommandList,
    tracker: &mut StateTracker,
    pack: &mut PackReader,
    sink: &mut S,
) -> Result<(), ReplayError<S::Error>> {
    // Resolve every draw key before emitting anything. A missing/corrupt shader
    // must not leave a half-replayed list.
    for entry in list.entries() {
        if let Entry::DrawIndexed { key, .. } = entry {
            pack.lookup(key)?;
        }
    }
    for entry in list.entries() {
        match *entry {
            Entry::Use {
                id,
                resource,
                subresource,
                required_state,
            } => {
                let barriers = tracker.process(Event::Use {
                    resource,
                    subresource,
                    required_state,
                })?;
                for barrier in barriers {
                    sink.barrier(barrier).map_err(ReplayError::Sink)?;
                }
                sink.use_resource(id, resource, required_state)
                    .map_err(ReplayError::Sink)?;
            }
            Entry::DrawIndexed { id, args, key } => {
                pack.lookup(&key)?;
                sink.draw_indexed(id, args, key)
                    .map_err(ReplayError::Sink)?;
            }
        }
    }
    sink.submit(list.submit_id()).map_err(ReplayError::Sink)
}
