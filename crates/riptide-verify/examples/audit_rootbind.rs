//! Audit PSV0 compute-resource slots against a root signature.
//!
//! The root signature can be supplied as a small text file:
//!
//! ```text
//! # class space first-register [count]
//! t 0 0 1
//! u 0 0 2
//! b 0 0 1
//! ```
//!
//! Without a file the audit uses an empty root signature and reports every
//! PSV0 resource as missing. The audit is offline; it does not create a device.

use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use riptide_dxbc::{Container, psv0::Psv0};
use riptide_render::pso::{
    DescriptorRange, DescriptorRangeType, RootParameter, RootParameterKind, RootSignatureDesc,
    ShaderVisibility,
};

/// One `t`/`u`/`b`/`s` register in a space.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Slot {
    class: char,
    space: u32,
    register: u32,
}

/// Slot coverage for one container/root-signature pair.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub covered: Vec<Slot>,
    pub missing: Vec<Slot>,
    pub extra: Vec<Slot>,
}

#[derive(Debug)]
pub enum AuditError {
    Container(String),
    NoPsv0,
    Psv0(String),
    Unbounded {
        class: char,
        space: u32,
        first: u32,
        last: u32,
    },
    UnknownResourceType(u32),
    RootRangeOverflow,
}

impl std::fmt::Display for AuditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Container(error) => write!(f, "DXBC container: {error}"),
            Self::NoPsv0 => f.write_str("compute PSV0 part is missing"),
            Self::Psv0(error) => write!(f, "PSV0: {error}"),
            Self::Unbounded {
                class,
                space,
                first,
                last,
            } => write!(
                f,
                "PSV0 {class}{first} space {space} has an unbounded range ({first}..={last})"
            ),
            Self::UnknownResourceType(kind) => write!(f, "unknown PSV0 resource type {kind}"),
            Self::RootRangeOverflow => f.write_str("root signature descriptor range overflows"),
        }
    }
}

impl std::error::Error for AuditError {}

fn psv0_payload(container: &[u8]) -> Result<&[u8], AuditError> {
    let parsed =
        Container::parse(container).map_err(|error| AuditError::Container(error.to_string()))?;
    let part = parsed
        .parts
        .iter()
        .find(|part| part.fourcc == *b"PSV0")
        .ok_or(AuditError::NoPsv0)?;
    Ok(&container[part.data_range.clone()])
}

fn psv_slots(payload: &[u8]) -> Result<BTreeSet<Slot>, AuditError> {
    let psv = Psv0::parse(payload).map_err(|error| AuditError::Psv0(error.to_string()))?;
    let mut slots = BTreeSet::new();
    for binding in psv.resources() {
        let class = match binding.resource_type {
            1 => 's',
            2 => 'b',
            3..=5 => 't',
            6..=9 => 'u',
            other => return Err(AuditError::UnknownResourceType(other)),
        };
        if binding.upper_bound == u32::MAX
            || binding.upper_bound.saturating_sub(binding.lower_bound) > 1 << 20
        {
            return Err(AuditError::Unbounded {
                class,
                space: binding.space,
                first: binding.lower_bound,
                last: binding.upper_bound,
            });
        }
        for register in binding.lower_bound..=binding.upper_bound {
            slots.insert(Slot {
                class,
                space: binding.space,
                register,
            });
        }
    }
    Ok(slots)
}

fn root_slots(root: &RootSignatureDesc<'_>) -> Result<BTreeSet<Slot>, AuditError> {
    let mut slots = BTreeSet::new();
    let mut add = |class, space, first: u32, count: u32| -> Result<(), AuditError> {
        if count == 0 {
            return Ok(());
        }
        let last = first
            .checked_add(count - 1)
            .ok_or(AuditError::RootRangeOverflow)?;
        for register in first..=last {
            slots.insert(Slot {
                class,
                space,
                register,
            });
        }
        Ok(())
    };
    for parameter in root.parameters {
        match parameter.parameter {
            RootParameterKind::DescriptorTable(ranges) => {
                for range in ranges {
                    let class = match range.range_type {
                        DescriptorRangeType::Srv => 't',
                        DescriptorRangeType::Uav => 'u',
                        DescriptorRangeType::Cbv => 'b',
                        DescriptorRangeType::Sampler => 's',
                    };
                    add(
                        class,
                        range.register_space,
                        range.base_shader_register,
                        range.num_descriptors,
                    )?;
                }
            }
            RootParameterKind::Cbv(desc) => add('b', desc.register_space, desc.shader_register, 1)?,
            RootParameterKind::Srv(desc) => add('t', desc.register_space, desc.shader_register, 1)?,
            RootParameterKind::Uav(desc) => add('u', desc.register_space, desc.shader_register, 1)?,
            RootParameterKind::Constants { .. } => {}
        }
    }
    for sampler in root.static_samplers {
        add('s', sampler.register_space, sampler.shader_register, 1)?;
    }
    Ok(slots)
}

/// Compare PSV0 resource slots with the supplied root signature.
pub fn audit(container: &[u8], root: &RootSignatureDesc<'_>) -> Result<Report, AuditError> {
    let psv = psv_slots(psv0_payload(container)?)?;
    let root = root_slots(root)?;
    Ok(Report {
        covered: psv.intersection(&root).copied().collect(),
        missing: psv.difference(&root).copied().collect(),
        extra: root.difference(&psv).copied().collect(),
    })
}

fn print_report(report: &Report) {
    for slot in &report.covered {
        println!(
            "{}{} space {} covered",
            slot.class.to_ascii_uppercase(),
            slot.register,
            slot.space
        );
    }
    for slot in &report.missing {
        println!(
            "{}{} space {} missing",
            slot.class.to_ascii_uppercase(),
            slot.register,
            slot.space
        );
    }
    for slot in &report.extra {
        println!(
            "{}{} space {} extra",
            slot.class.to_ascii_uppercase(),
            slot.register,
            slot.space
        );
    }
}

fn read_rootbind(path: &Path) -> Result<Vec<DescriptorRange>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut ranges = Vec::new();
    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 3 || fields.len() > 4 {
            return Err(format!(
                "{}:{}: expected class space register [count]",
                path.display(),
                line_no + 1
            ));
        }
        let range_type = match fields[0] {
            "t" => DescriptorRangeType::Srv,
            "u" => DescriptorRangeType::Uav,
            "b" => DescriptorRangeType::Cbv,
            "s" => DescriptorRangeType::Sampler,
            other => {
                return Err(format!(
                    "{}:{}: unknown class {other:?}",
                    path.display(),
                    line_no + 1
                ));
            }
        };
        let space = fields[1]
            .parse()
            .map_err(|_| format!("{}:{}: bad space", path.display(), line_no + 1))?;
        let register = fields[2]
            .parse()
            .map_err(|_| format!("{}:{}: bad register", path.display(), line_no + 1))?;
        let count = fields
            .get(3)
            .map_or(Ok(1), |value| value.parse())
            .map_err(|_| format!("{}:{}: bad count", path.display(), line_no + 1))?;
        ranges.push(DescriptorRange {
            range_type,
            num_descriptors: count,
            base_shader_register: register,
            register_space: space,
            flags: 0,
            offset_in_descriptors_from_table_start: u32::MAX,
        });
    }
    Ok(ranges)
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: audit_rootbind <container.dxbc> [rootbind.txt]");
        return ExitCode::from(2);
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "audit_rootbind: cannot read {}: {error}",
                Path::new(&path).display()
            );
            return ExitCode::FAILURE;
        }
    };
    let ranges = match args.next().map(PathBuf::from) {
        Some(path) => match read_rootbind(&path) {
            Ok(ranges) => ranges,
            Err(error) => {
                eprintln!("audit_rootbind: {error}");
                return ExitCode::from(2);
            }
        },
        None => Vec::new(),
    };
    let parameters = if ranges.is_empty() {
        Vec::new()
    } else {
        vec![RootParameter {
            parameter: RootParameterKind::DescriptorTable(&ranges),
            shader_visibility: ShaderVisibility::All,
        }]
    };
    let root = RootSignatureDesc {
        parameters: &parameters,
        static_samplers: &[],
        flags: 0,
    };
    match audit(&bytes, &root) {
        Ok(report) => {
            print_report(&report);
            if report.missing.is_empty() && report.extra.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("audit_rootbind: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use riptide_dxbc::psv0::{
        ComputeResourceBinding, ComputeResourceKind, ResourceViewKind, RuntimeVersion,
    };

    const TEMPLATE: &[u8] =
        include_bytes!("../../riptide-dxbc/tests/fixtures/cs_resources/cs_6_0.dxbc");

    fn container(bindings: &[ComputeResourceBinding]) -> Vec<u8> {
        let psv =
            Psv0::build_compute_with_resources([4, 2, 1], RuntimeVersion::V4, "main", bindings)
                .unwrap();
        Container::parse(TEMPLATE)
            .unwrap()
            .replace_part(*b"PSV0", &psv.to_bytes())
            .unwrap()
    }

    fn bindings() -> [ComputeResourceBinding; 3] {
        [
            ComputeResourceBinding {
                kind: ComputeResourceKind::ConstantBuffer,
                space: 0,
                first_register: 0,
                last_register: 0,
            },
            ComputeResourceBinding {
                kind: ComputeResourceKind::Srv(ResourceViewKind::Texture2D),
                space: 0,
                first_register: 0,
                last_register: 0,
            },
            ComputeResourceBinding {
                kind: ComputeResourceKind::Uav {
                    kind: ResourceViewKind::RawBuffer,
                    has_counter: false,
                    used_by_atomic64: false,
                },
                space: 0,
                first_register: 0,
                last_register: 1,
            },
        ]
    }

    fn ranges(register_b: u32) -> [DescriptorRange; 3] {
        [
            DescriptorRange {
                range_type: DescriptorRangeType::Srv,
                num_descriptors: 1,
                base_shader_register: 0,
                register_space: 0,
                flags: 0,
                offset_in_descriptors_from_table_start: u32::MAX,
            },
            DescriptorRange {
                range_type: DescriptorRangeType::Uav,
                num_descriptors: 2,
                base_shader_register: 0,
                register_space: 0,
                flags: 0,
                offset_in_descriptors_from_table_start: u32::MAX,
            },
            DescriptorRange {
                range_type: DescriptorRangeType::Cbv,
                num_descriptors: 1,
                base_shader_register: register_b,
                register_space: 0,
                flags: 0,
                offset_in_descriptors_from_table_start: u32::MAX,
            },
        ]
    }

    #[test]
    fn positive_t0_u0_u1_b0_is_fully_covered() {
        let data = container(&bindings());
        let ranges = ranges(0);
        let parameters = [RootParameter {
            parameter: RootParameterKind::DescriptorTable(&ranges),
            shader_visibility: ShaderVisibility::All,
        }];
        let root = RootSignatureDesc {
            parameters: &parameters,
            static_samplers: &[],
            flags: 0,
        };
        let report = audit(&data, &root).unwrap();
        assert!(report.missing.is_empty(), "{:?}", report.missing);
        assert!(report.extra.is_empty(), "{:?}", report.extra);
        assert_eq!(report.covered.len(), 4);
    }

    #[test]
    fn moving_b0_to_b1_names_missing_and_extra() {
        let data = container(&bindings());
        let ranges = ranges(1);
        let parameters = [RootParameter {
            parameter: RootParameterKind::DescriptorTable(&ranges),
            shader_visibility: ShaderVisibility::All,
        }];
        let root = RootSignatureDesc {
            parameters: &parameters,
            static_samplers: &[],
            flags: 0,
        };
        let report = audit(&data, &root).unwrap();
        assert_eq!(
            report.missing,
            vec![Slot {
                class: 'b',
                space: 0,
                register: 0
            }]
        );
        assert_eq!(
            report.extra,
            vec![Slot {
                class: 'b',
                space: 0,
                register: 1
            }]
        );
    }

    #[test]
    fn missing_psv0_is_named() {
        let data = container(&bindings());
        let mut without = data;
        if let Ok(parsed) = Container::parse(&without)
            && let Some(part) = parsed.parts.iter().find(|part| part.fourcc == *b"PSV0")
        {
            without[part.header_offset..part.header_offset + 4].copy_from_slice(b"XXXX");
        }
        let ranges = ranges(0);
        let parameters = [RootParameter {
            parameter: RootParameterKind::DescriptorTable(&ranges),
            shader_visibility: ShaderVisibility::All,
        }];
        let root = RootSignatureDesc {
            parameters: &parameters,
            static_samplers: &[],
            flags: 0,
        };
        assert!(matches!(audit(&without, &root), Err(AuditError::NoPsv0)));
    }
}
