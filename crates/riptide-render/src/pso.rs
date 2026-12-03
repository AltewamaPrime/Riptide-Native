//! Validate pack shaders and describe D3D12 pipelines without opening a device.
//!
//! These types are not FFI structs. The device adapter maps slices to pointer/count
//! pairs and maps fields to their D3D12 counterparts. Mesh pipelines use a
//! pipeline-state stream with an `MS` subobject, not the legacy graphics API.
//! Stream output, index strip cuts, and cached PSO blobs are not used.

mod state;

pub use state::*;

use std::marker::PhantomData;

use riptide_pack::{Pack, PackLookupError, PackMiss, PackReader, PipelineKey, Stage};

/// The pipeline kind and its non-shader state.
#[derive(Clone, Copy, Debug)]
pub enum PipelineKind<'a> {
    Graphics(&'a GraphicsState<'a>),
    Compute(ComputeState),
}

/// Fields for a graphics PSO. `ms` maps to the mesh shader stream subobject.
#[derive(Debug, PartialEq)]
pub struct GraphicsPipelineDesc<'a, R> {
    pub root_signature: &'a R,
    pub vs: Option<&'a [u8]>,
    pub ps: Option<&'a [u8]>,
    pub ms: Option<&'a [u8]>,
    pub input_layout: &'a [InputElementDesc<'a>],
    pub blend_state: BlendDesc,
    pub sample_mask: u32,
    pub rasterizer_state: RasterizerDesc,
    pub depth_stencil_state: DepthStencilDesc,
    pub primitive_topology_type: PrimitiveTopologyType,
    pub num_render_targets: u32,
    pub rtv_formats: [Format; MAX_RENDER_TARGETS],
    pub dsv_format: Format,
    pub sample_desc: SampleDesc,
    pub node_mask: u32,
    pub flags: u32,
}

/// Fields for `D3D12_COMPUTE_PIPELINE_STATE_DESC`.
#[derive(Debug, PartialEq)]
pub struct ComputePipelineDesc<'a, R> {
    pub root_signature: &'a R,
    pub cs: &'a [u8],
    pub node_mask: u32,
    pub flags: u32,
}

/// Creation operations. Handles own their device resources, if any.
pub trait PipelineDevice {
    type RootSignature;
    type Pipeline;
    type Error: std::error::Error;

    fn create_root_signature(
        &mut self,
        desc: &RootSignatureDesc<'_>,
    ) -> Result<Self::RootSignature, Self::Error>;

    fn create_graphics_pipeline(
        &mut self,
        desc: &GraphicsPipelineDesc<'_, Self::RootSignature>,
    ) -> Result<Self::Pipeline, Self::Error>;

    fn create_compute_pipeline(
        &mut self,
        desc: &ComputePipelineDesc<'_, Self::RootSignature>,
    ) -> Result<Self::Pipeline, Self::Error>;
}

/// A lazy shader source. The returned slice is valid for this source borrow.
pub trait PipelineSource {
    fn resolve(&mut self, key: &PipelineKey, stage: Stage) -> Result<&[u8], SourceError>;
}

/// Why a pipeline source could not return the requested blob.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
pub enum SourceError {
    #[error(transparent)]
    Pack(#[from] PackLookupError),
    #[error("source stage {found:?} does not match requested stage {requested:?}")]
    StageMismatch { requested: Stage, found: Stage },
}

/// A lazy source backed by a `PackReader`. The first resolve verifies the blob
/// hash; later resolves of the same entry do not hash it again.
pub struct PackSource<'a> {
    reader: PackReader,
    marker: PhantomData<&'a [u8]>,
}

impl<'a> PackSource<'a> {
    /// Open a pack. Structure and root are checked here; blobs are checked on
    /// first use by `PipelineSource::resolve`.
    pub fn open(bytes: Vec<u8>) -> Result<Self, riptide_pack::PackError> {
        Ok(Self {
            reader: PackReader::open(bytes)?,
            marker: PhantomData,
        })
    }

    pub fn root_hash(&self) -> [u8; 32] {
        self.reader.root_hash()
    }

    pub fn coverage(&self) -> &riptide_pack::Coverage {
        self.reader.coverage()
    }

    pub fn blob_hashes(&self) -> u64 {
        self.reader.blob_hashes()
    }

    pub fn entries(&self) -> impl Iterator<Item = riptide_pack::Entry> + '_ {
        self.reader.entries()
    }
}

impl PipelineSource for PackSource<'_> {
    fn resolve(&mut self, key: &PipelineKey, stage: Stage) -> Result<&[u8], SourceError> {
        if key.stage != stage {
            return Err(SourceError::StageMismatch {
                requested: stage,
                found: key.stage,
            });
        }
        self.reader.lookup(key).map_err(SourceError::from)
    }
}

/// The created pipeline and the root signature it uses.
#[derive(Debug, PartialEq)]
pub struct CreatedPipeline<R, P> {
    pub pipeline: P,
    pub root_signature: R,
}

/// The handles or typed failure from a pipeline creation request.
pub type CreatePipelineResult<D> = Result<
    CreatedPipeline<<D as PipelineDevice>::RootSignature, <D as PipelineDevice>::Pipeline>,
    PsoError<<D as PipelineDevice>::Error>,
>;

/// Why a PSO could not be built or created.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum PsoError<E> {
    #[error(transparent)]
    PackMiss(#[from] PackMiss),
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error("unsupported shader stage {stage:?} for pack key {key:02x?}")]
    UnsupportedStage { stage: Stage, key: [u8; 32] },
    #[error("empty bytecode for {stage:?} at pack key {key:02x?}")]
    EmptyBytecode { stage: Stage, key: [u8; 32] },
    #[error("multiple shaders for stage {stage:?} (pack key {key:02x?})")]
    DuplicateStage { stage: Stage, key: [u8; 32] },
    #[error("graphics requires a VS or MS shader")]
    MissingVertexOrMesh,
    #[error("compute requires a CS shader")]
    MissingCompute,
    #[error("compute and graphics shader stages cannot be mixed")]
    MixedStages,
    #[error("a graphics pipeline cannot use VS and MS together")]
    VertexAndMesh,
    #[error("a mesh pipeline cannot have an input layout")]
    MeshInputLayout,
    #[error("graphics has {count} render targets; at most 8 are supported")]
    TooManyRenderTargets { count: usize },
    #[error("could not create root signature: {0}")]
    RootSignature(#[source] E),
    #[error("could not create pipeline: {0}")]
    Pipeline(#[source] E),
}

/// Resolve `keys` in order and validate the pipeline before calling the device.
/// Graphics needs exactly one of VS and MS, with an optional PS. Compute needs
/// only CS. A validation or pack error makes no creation calls.
///
/// Pack v1 folds stage and canonical flags into each key. It returns the blob,
/// not those flags; `kind` supplies the PSO state explicitly. The root signature
/// description is passed to the device for serialization and validation.
pub fn build_and_create<D: PipelineDevice>(
    device: &mut D,
    pack: &mut Pack<'_>,
    keys: &[PipelineKey],
    root_desc: &RootSignatureDesc<'_>,
    kind: PipelineKind<'_>,
) -> CreatePipelineResult<D> {
    let (mut vs, mut ps, mut ms, mut cs) = (None, None, None, None);
    for &key in keys {
        let blob = pack.resolve(key)?;
        let slot = match key.stage {
            Stage::Vs => &mut vs,
            Stage::Ps => &mut ps,
            Stage::Ms => &mut ms,
            Stage::Cs => &mut cs,
            Stage::Hs | Stage::Ds | Stage::Gs | Stage::As => {
                return Err(PsoError::UnsupportedStage {
                    stage: key.stage,
                    key: key.hash,
                });
            }
        };
        if blob.is_empty() {
            return Err(PsoError::EmptyBytecode {
                stage: key.stage,
                key: key.hash,
            });
        }
        if slot.replace(blob).is_some() {
            return Err(PsoError::DuplicateStage {
                stage: key.stage,
                key: key.hash,
            });
        }
    }

    if cs.is_some() && (vs.is_some() || ps.is_some() || ms.is_some()) {
        return Err(PsoError::MixedStages);
    }
    let (root_signature, pipeline) = match kind {
        PipelineKind::Graphics(state) => {
            if vs.is_none() && ms.is_none() {
                return Err(PsoError::MissingVertexOrMesh);
            }
            if ms.is_some() {
                if vs.is_some() {
                    return Err(PsoError::VertexAndMesh);
                }
                if !state.input_layout.is_empty() {
                    return Err(PsoError::MeshInputLayout);
                }
            }
            let mut rtv_formats = [Format::UNKNOWN; MAX_RENDER_TARGETS];
            let count = state.rtv_formats.len();
            rtv_formats
                .get_mut(..count)
                .ok_or(PsoError::TooManyRenderTargets { count })?
                .copy_from_slice(state.rtv_formats);
            let root_signature = device
                .create_root_signature(root_desc)
                .map_err(PsoError::RootSignature)?;
            let pipeline = device
                .create_graphics_pipeline(&GraphicsPipelineDesc {
                    root_signature: &root_signature,
                    vs,
                    ps,
                    ms,
                    input_layout: state.input_layout,
                    blend_state: state.blend_state,
                    sample_mask: state.sample_mask,
                    rasterizer_state: state.rasterizer_state,
                    depth_stencil_state: state.depth_stencil_state,
                    primitive_topology_type: state.primitive_topology_type,
                    num_render_targets: count as u32,
                    rtv_formats,
                    dsv_format: state.dsv_format,
                    sample_desc: state.sample_desc,
                    node_mask: state.node_mask,
                    flags: state.flags,
                })
                .map_err(PsoError::Pipeline)?;
            (root_signature, pipeline)
        }
        PipelineKind::Compute(state) => {
            let cs = cs.ok_or(PsoError::MissingCompute)?;
            let root_signature = device
                .create_root_signature(root_desc)
                .map_err(PsoError::RootSignature)?;
            let pipeline = device
                .create_compute_pipeline(&ComputePipelineDesc {
                    root_signature: &root_signature,
                    cs,
                    node_mask: state.node_mask,
                    flags: state.flags,
                })
                .map_err(PsoError::Pipeline)?;
            (root_signature, pipeline)
        }
    };
    Ok(CreatedPipeline {
        pipeline,
        root_signature,
    })
}

/// Resolve `keys` through a lazy source, validate them, then create the PSO.
///
/// The source borrow ends after each blob is copied, so a caller can reuse the
/// same `PackSource` for repeated builds. Pack/root errors are reported by name
/// through `SourceError`; the source is queried before any device call.
pub fn build_and_create_from_source<D, S>(
    device: &mut D,
    source: &mut S,
    keys: &[PipelineKey],
    root_desc: &RootSignatureDesc<'_>,
    kind: PipelineKind<'_>,
) -> CreatePipelineResult<D>
where
    D: PipelineDevice,
    S: PipelineSource,
{
    let (mut vs, mut ps, mut ms, mut cs) = (None, None, None, None);
    for &key in keys {
        let blob = source.resolve(&key, key.stage)?.to_vec();
        let slot = match key.stage {
            Stage::Vs => &mut vs,
            Stage::Ps => &mut ps,
            Stage::Ms => &mut ms,
            Stage::Cs => &mut cs,
            Stage::Hs | Stage::Ds | Stage::Gs | Stage::As => {
                return Err(PsoError::UnsupportedStage {
                    stage: key.stage,
                    key: key.hash,
                });
            }
        };
        if blob.is_empty() {
            return Err(PsoError::EmptyBytecode {
                stage: key.stage,
                key: key.hash,
            });
        }
        if slot.replace(blob).is_some() {
            return Err(PsoError::DuplicateStage {
                stage: key.stage,
                key: key.hash,
            });
        }
    }

    if cs.is_some() && (vs.is_some() || ps.is_some() || ms.is_some()) {
        return Err(PsoError::MixedStages);
    }
    let (root_signature, pipeline) = match kind {
        PipelineKind::Graphics(state) => {
            if vs.is_none() && ms.is_none() {
                return Err(PsoError::MissingVertexOrMesh);
            }
            if ms.is_some() {
                if vs.is_some() {
                    return Err(PsoError::VertexAndMesh);
                }
                if !state.input_layout.is_empty() {
                    return Err(PsoError::MeshInputLayout);
                }
            }
            let mut rtv_formats = [Format::UNKNOWN; MAX_RENDER_TARGETS];
            let count = state.rtv_formats.len();
            rtv_formats
                .get_mut(..count)
                .ok_or(PsoError::TooManyRenderTargets { count })?
                .copy_from_slice(state.rtv_formats);
            let root_signature = device
                .create_root_signature(root_desc)
                .map_err(PsoError::RootSignature)?;
            let pipeline = device
                .create_graphics_pipeline(&GraphicsPipelineDesc {
                    root_signature: &root_signature,
                    vs: vs.as_deref(),
                    ps: ps.as_deref(),
                    ms: ms.as_deref(),
                    input_layout: state.input_layout,
                    blend_state: state.blend_state,
                    sample_mask: state.sample_mask,
                    rasterizer_state: state.rasterizer_state,
                    depth_stencil_state: state.depth_stencil_state,
                    primitive_topology_type: state.primitive_topology_type,
                    num_render_targets: count as u32,
                    rtv_formats,
                    dsv_format: state.dsv_format,
                    sample_desc: state.sample_desc,
                    node_mask: state.node_mask,
                    flags: state.flags,
                })
                .map_err(PsoError::Pipeline)?;
            (root_signature, pipeline)
        }
        PipelineKind::Compute(state) => {
            let cs = cs.as_deref().ok_or(PsoError::MissingCompute)?;
            let root_signature = device
                .create_root_signature(root_desc)
                .map_err(PsoError::RootSignature)?;
            let pipeline = device
                .create_compute_pipeline(&ComputePipelineDesc {
                    root_signature: &root_signature,
                    cs,
                    node_mask: state.node_mask,
                    flags: state.flags,
                })
                .map_err(PsoError::Pipeline)?;
            (root_signature, pipeline)
        }
    };
    Ok(CreatedPipeline {
        pipeline,
        root_signature,
    })
}
