//! Single-instruction fixtures (issue #1026).
//!
//! Each file under `tests/fixtures/instructions/` is named for one mnemonic
//! and holds one or more `case` blocks:
//!
//! ```text
//! case
//! words: be850385 bf810000
//! text:  s_mov_b32 s5, 5
//! value: 0x00000005
//! scc:   untouched
//! ```
//!
//! * `words` are hand-assembled GFX10 dwords, hex, at most two per line.
//!   Repeating the key continues the same program.
//! * `text` is the decoder's SP3 form of the instruction under test: the last
//!   instruction before the trailing `s_endpgm`.
//! * `value` is the constant its destination must trace to at the IR, or `-`
//!   when the operands are registers. This is a semantic assertion: a wrong
//!   expectation fails before the lowering's constant fold could hide it.
//! * `value_hi` is the same assertion for the high dword of a 64-bit
//!   destination pair; it requires a constant `value`.
//! * `scc` is `zero`, `nonzero`, or `untouched` for the instruction's SCC.
//!
//! The tracer below knows the integer operations of the seed instructions.
//! A new fixture with a constant `value` extends it with that instruction's
//! arithmetic; a register-only fixture uses `-`.

use std::fs;
use std::path::{Path, PathBuf};

use super::lower::{Parts, lower};
use crate::gfx10::{self, Fields, Operand};
use crate::ir::{self, Inst, Program, Reg, Value};
use crate::native::{ComputeIo, HwStage, NativeProgram, StageIo};
use crate::{io, resource, structure};

const FIXTURE_DIR: &str = "tests/fixtures/instructions";
const MAX_TRACE_DEPTH: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scc {
    Zero,
    Nonzero,
    Untouched,
}

struct Case {
    line: usize,
    words: Vec<u32>,
    text: String,
    value: Option<u32>,
    value_hi: Option<u32>,
    scc: Scc,
}

#[test]
fn instruction_fixtures_match_their_expected_values() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_DIR);
    let mut files = fixture_files(&directory);
    files.sort();
    assert!(
        !files.is_empty(),
        "no instruction fixtures under {}",
        directory.display()
    );

    for path in files {
        let mnemonic = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_else(|| panic!("{}: file name is not UTF-8", path.display()));
        let cases = parse_fixture(&path);
        assert!(!cases.is_empty(), "{}: no cases", path.display());
        for case in cases {
            run_case(mnemonic, &path, &case);
        }
    }
}

fn fixture_files(directory: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(directory).unwrap_or_else(|error| {
        panic!(
            "cannot read instruction fixtures at {}: {error}",
            directory.display()
        )
    });
    entries
        .map(|entry| entry.expect("fixture directory entry").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("txt"))
        .collect()
}

fn parse_fixture(path: &Path) -> Vec<Case> {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: cannot read: {error}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    let mut cases = Vec::new();
    let mut current: Option<CaseBuilder> = None;

    for (index, raw) in lines.iter().enumerate() {
        let number = index + 1;
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "case" {
            if let Some(case) = current.take() {
                cases.push(case.finish(path));
            }
            current = Some(CaseBuilder::new(number));
            continue;
        }
        let Some(case) = current.as_mut() else {
            panic!(
                "{}:{number}: expected `case` before `{line}`",
                path.display()
            );
        };
        let Some((key, value)) = line.split_once(':') else {
            panic!(
                "{}:{number}: expected `key: value`, found `{line}`",
                path.display()
            );
        };
        case.set(path, number, key.trim(), value.trim());
    }
    if let Some(case) = current {
        cases.push(case.finish(path));
    }
    cases
}

struct CaseBuilder {
    line: usize,
    words: Vec<u32>,
    text: Option<String>,
    value: Option<Option<u32>>,
    value_hi: Option<u32>,
    scc: Option<Scc>,
}

impl CaseBuilder {
    fn new(line: usize) -> Self {
        Self {
            line,
            words: Vec::new(),
            text: None,
            value: None,
            value_hi: None,
            scc: None,
        }
    }

    fn set(&mut self, path: &Path, line: usize, key: &str, value: &str) {
        match key {
            "words" => {
                for word in value.split_whitespace() {
                    let digits = word.trim_start_matches("0x");
                    let word = u32::from_str_radix(digits, 16).unwrap_or_else(|_| {
                        panic!("{}:{line}: `{word}` is not a hex dword", path.display())
                    });
                    self.words.push(word);
                }
            }
            "text" => {
                if self.text.is_some() {
                    panic!("{}:{line}: duplicate `text:`", path.display());
                }
                self.text = Some(value.to_owned());
            }
            "value" => {
                if self.value.is_some() {
                    panic!("{}:{line}: duplicate `value:`", path.display());
                }
                self.value = Some(if value == "-" {
                    None
                } else {
                    let digits = value.trim_start_matches("0x");
                    Some(u32::from_str_radix(digits, 16).unwrap_or_else(|_| {
                        panic!("{}:{line}: `{value}` is not a hex value", path.display())
                    }))
                });
            }
            "value_hi" => {
                if self.value_hi.is_some() {
                    panic!("{}:{line}: duplicate `value_hi:`", path.display());
                }
                let digits = value.trim_start_matches("0x");
                self.value_hi = Some(u32::from_str_radix(digits, 16).unwrap_or_else(|_| {
                    panic!("{}:{line}: `{value}` is not a hex value", path.display())
                }));
            }
            "scc" => {
                if self.scc.is_some() {
                    panic!("{}:{line}: duplicate `scc:`", path.display());
                }
                self.scc = Some(match value {
                    "zero" => Scc::Zero,
                    "nonzero" => Scc::Nonzero,
                    "untouched" => Scc::Untouched,
                    _ => panic!(
                        "{}:{line}: `scc:` must be zero, nonzero or untouched",
                        path.display()
                    ),
                });
            }
            _ => panic!("{}:{line}: unknown key `{key}`", path.display()),
        }
    }

    fn finish(self, path: &Path) -> Case {
        let at = format!("{}:{}", path.display(), self.line);
        assert!(!self.words.is_empty(), "{at}: case has no words");
        let text = self
            .text
            .unwrap_or_else(|| panic!("{at}: case has no text"));
        let value = self
            .value
            .unwrap_or_else(|| panic!("{at}: case has no value (`-` for registers)"));
        if value.is_none() && self.value_hi.is_some() {
            panic!("{at}: `value_hi:` needs a constant `value:`");
        }
        let scc = self.scc.unwrap_or_else(|| panic!("{at}: case has no scc"));
        Case {
            line: self.line,
            words: self.words,
            text,
            value,
            value_hi: self.value_hi,
            scc,
        }
    }
}

fn run_case(mnemonic: &str, path: &Path, case: &Case) {
    let at = format!("{}:{}", path.display(), case.line);
    let code: Vec<u8> = case
        .words
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();

    let decoded = gfx10::decode(&code)
        .unwrap_or_else(|error| panic!("{at}: decoder rejected the words: {error}"));
    let target = decoded
        .iter()
        .rev()
        .find(|instruction| {
            !instruction
                .name()
                .is_some_and(|name| name.starts_with("s_endpgm"))
        })
        .unwrap_or_else(|| panic!("{at}: no instruction before s_endpgm"));
    assert_eq!(
        target.name(),
        Some(mnemonic),
        "{at}: the file must be named for the instruction under test"
    );
    assert_eq!(target.text(false), case.text, "{at}: decoder text differs");

    let program = ir::build(&code, false, 256)
        .unwrap_or_else(|error| panic!("{at}: IR build rejected the words: {error}"));
    let instruction = program
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .find(|instruction| instruction.machine.offset == target.offset)
        .unwrap_or_else(|| panic!("{at}: the decoded instruction is not in the IR"));
    assert_eq!(
        instruction.name(),
        mnemonic,
        "{at}: the IR instruction changed name"
    );

    let destination = destination(instruction)
        .unwrap_or_else(|| panic!("{at}: the harness cannot name the destination"));
    let destination_value = instruction
        .write(destination)
        .unwrap_or_else(|| panic!("{at}: the IR does not write the destination"));
    let traced = traced_constant(&program, destination_value);
    match case.value {
        Some(expected) => {
            let actual = traced.unwrap_or_else(|| {
                panic!("{at}: destination did not trace to a constant (expected {expected:#010x})")
            });
            assert_eq!(
                actual, expected,
                "{at}: destination traced to a different constant"
            );
        }
        None => assert_eq!(
            traced, None,
            "{at}: `value: -` needs register operands, but the destination is constant"
        ),
    }
    if let Some(expected) = case.value_hi {
        let high = pair_high(instruction, destination)
            .unwrap_or_else(|| panic!("{at}: `value_hi:` needs a destination pair"));
        let high = instruction
            .write(high)
            .unwrap_or_else(|| panic!("{at}: the IR does not write the high dword"));
        let actual = traced_constant(&program, high).unwrap_or_else(|| {
            panic!("{at}: high dword did not trace to a constant (expected {expected:#010x})")
        });
        assert_eq!(
            actual, expected,
            "{at}: high dword traced to a different constant"
        );
    }

    match case.scc {
        Scc::Untouched => assert!(
            instruction.write(Reg::Scc).is_none(),
            "{at}: `scc: untouched`, but the instruction writes SCC"
        ),
        Scc::Zero | Scc::Nonzero => {
            assert!(
                instruction.write(Reg::Scc).is_some(),
                "{at}: `scc:` names a result, but the instruction writes no SCC"
            );
            let nonzero = scc_nonzero(&program, instruction).unwrap_or_else(|| {
                panic!("{at}: the harness cannot evaluate this instruction's SCC")
            });
            let expected = case.scc == Scc::Nonzero;
            assert_eq!(nonzero, expected, "{at}: SCC differs");
        }
    }

    let native = NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 256,
        layout: vec![],
        used: vec![],
        io: StageIo::Cs(ComputeIo {
            rsrc2: 0,
            threads: [1, 1, 1],
        }),
        code,
    };
    let structured = structure::structure(&program)
        .unwrap_or_else(|error| panic!("{at}: structurisation failed: {error}"));
    let resources = resource::track(&program, &native.layout, native.stage, Some(&structured))
        .unwrap_or_else(|error| panic!("{at}: resource tracking failed: {error}"));
    let raised = io::raise(&program, &native)
        .unwrap_or_else(|error| panic!("{at}: io raising failed: {error}"));
    let lowered = lower(&Parts {
        native: &native,
        p: &program,
        st: &structured,
        io: &raised,
        res: &resources,
        inputs: vec![],
        outputs: vec![],
        prims: vec![],
        mesh_stride: 0,
    })
    .unwrap_or_else(|error| panic!("{at}: lowering failed: {error}"));

    // An unused result is allowed to stay `Missing`, so the arm is proven
    // here: its destination must lower to the same constant the IR traced.
    // A missing or wrong arm fails the case even though nothing consumes the
    // value. The destination can be a VGPR (a VOP3 mad) or an SGPR.
    if let Some(expected) = case.value {
        let lowered_value = lowered
            .scalar_values
            .get(&destination_value)
            .copied()
            .flatten()
            .unwrap_or_else(|| panic!("{at}: the lowering left the destination uncomputed"));
        assert_eq!(
            lowered_value, expected,
            "{at}: lowering evaluated a different constant"
        );
        if let Some(expected) = case.value_hi {
            let high = pair_high(instruction, destination)
                .unwrap_or_else(|| panic!("{at}: `value_hi:` needs a destination pair"));
            let high = instruction
                .write(high)
                .unwrap_or_else(|| panic!("{at}: the IR does not write the high dword"));
            let lowered_high = lowered
                .scalar_values
                .get(&high)
                .copied()
                .flatten()
                .unwrap_or_else(|| panic!("{at}: the lowering left the high dword uncomputed"));
            assert_eq!(
                lowered_high, expected,
                "{at}: lowering evaluated a different high dword"
            );
        }
    }
}

fn destination(instruction: &Inst) -> Option<Reg> {
    match &instruction.fields {
        Fields::Sop {
            dst: Some(Operand::Scalar { code, .. }),
            ..
        } => Some(Reg::S(*code)),
        Fields::Valu(fields) => match fields.dst {
            Some(Operand::Vector { reg, .. }) => Some(Reg::V(reg)),
            Some(Operand::Scalar { code, .. }) => Some(Reg::S(code)),
            _ => None,
        },
        _ => None,
    }
}

/// The high dword of a 64-bit destination pair.
fn pair_high(instruction: &Inst, reg: Reg) -> Option<Reg> {
    let dwords = match &instruction.fields {
        Fields::Sop {
            dst: Some(Operand::Scalar { dwords, .. }),
            ..
        } => *dwords,
        Fields::Valu(fields) => match fields.dst {
            Some(Operand::Vector { dwords, .. } | Operand::Scalar { dwords, .. }) => dwords,
            _ => return None,
        },
        _ => return None,
    };
    if dwords != 2 {
        return None;
    }
    match reg {
        Reg::S(code) => Some(Reg::S(code + 1)),
        Reg::V(reg) => Some(Reg::V(reg + 1)),
        Reg::Scc => None,
    }
}

/// The constant a value comes from, through the integer operations the seed
/// fixtures use. `None` means the value depends on a register or an operation
/// the tracer does not evaluate.
fn traced_constant(program: &Program, value: Value) -> Option<u32> {
    trace(program, value, 0)
}

fn trace(program: &Program, value: Value, depth: u32) -> Option<u32> {
    if depth > MAX_TRACE_DEPTH {
        return None;
    }
    let instruction = program
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .find(|instruction| {
            instruction
                .writes
                .iter()
                .any(|(_, written)| *written == value)
        })?;
    match &instruction.fields {
        Fields::Sop { src, imm, .. } => match instruction.name() {
            "s_mov_b32" => operand_constant(program, instruction, src.first()?, depth),
            "s_movrels_b32" => {
                let Operand::Scalar { code, .. } = *src.first()? else {
                    return None;
                };
                let m0 = instruction.read(Reg::S(ir::M0))?;
                let index = u16::try_from(trace(program, m0, depth + 1)?).ok()?;
                let selected = u16::from(code).checked_add(index)?;
                let selected = u8::try_from(selected).ok()?;
                if selected > ir::LAST_SGPR {
                    // The lowering's select chain keeps its zero seed.
                    return Some(0);
                }
                trace(program, instruction.read(Reg::S(selected))?, depth + 1)
            }
            "s_movk_i32" => Some(((*imm)? as i16) as u32),
            "s_cmov_b32" => {
                if scc_constant(program, instruction, depth)? {
                    operand_constant(program, instruction, src.first()?, depth)
                } else {
                    let Fields::Sop { dst: Some(dst), .. } = &instruction.fields else {
                        return None;
                    };
                    operand_constant(program, instruction, dst, depth)
                }
            }
            "s_cmovk_i32" => {
                if scc_constant(program, instruction, depth)? {
                    Some(((*imm)? as i16) as u32)
                } else {
                    let Fields::Sop { dst: Some(dst), .. } = &instruction.fields else {
                        return None;
                    };
                    operand_constant(program, instruction, dst, depth)
                }
            }
            "s_sext_i32_i16" => {
                let a = operand_constant(program, instruction, src.first()?, depth)?;
                Some((a as u16 as i16 as i32) as u32)
            }
            "s_bfe_u32" | "s_bfe_i32" => {
                let field = operand_constant(program, instruction, src.first()?, depth)?;
                let control = operand_constant(program, instruction, src.get(1)?, depth)?;
                Some(bfe(field, control, instruction.name() == "s_bfe_i32"))
            }
            "s_bfe_u64" | "s_bfe_i64" => {
                let signed = instruction.name() == "s_bfe_i64";
                let field = constant64(program, instruction, src.first()?, depth, signed)?;
                let control = operand_constant(program, instruction, src.get(1)?, depth)?;
                let extracted = bfe64(field, control, signed);
                let half = instruction
                    .writes
                    .iter()
                    .position(|(_, written)| *written == value)?;
                (half < 2).then(|| (extracted >> (32 * half)) as u32)
            }
            "s_absdiff_i32" => {
                let a = operand_constant(program, instruction, src.first()?, depth)?;
                let b = operand_constant(program, instruction, src.get(1)?, depth)?;
                Some((a as i32).wrapping_sub(b as i32).wrapping_abs() as u32)
            }
            "s_bitreplicate_b64_b32" => {
                let source = operand_constant(program, instruction, src.first()?, depth)?;
                let replicated = bitreplicate(source);
                let half = instruction
                    .writes
                    .iter()
                    .position(|(_, written)| *written == value)?;
                (half < 2).then(|| (replicated >> (32 * half)) as u32)
            }
            "s_pack_ll_b32_b16" | "s_pack_lh_b32_b16" | "s_pack_hh_b32_b16" => {
                let a = operand_constant(program, instruction, src.first()?, depth)?;
                let b = operand_constant(program, instruction, src.get(1)?, depth)?;
                Some(pack(instruction.name(), a, b))
            }
            "s_bfm_b64" => {
                let width = operand_constant(program, instruction, src.first()?, depth)?;
                let at = operand_constant(program, instruction, src.get(1)?, depth)?;
                let mask = ((1u64 << (width & 63)).wrapping_sub(1)) << (at & 63);
                let half = instruction
                    .writes
                    .iter()
                    .position(|(_, written)| *written == value)?;
                (half < 2).then(|| (mask >> (32 * half)) as u32)
            }
            "s_bcnt0_i32_b32" => {
                let a = operand_constant(program, instruction, src.first()?, depth)?;
                Some(32 - a.count_ones())
            }
            "s_bcnt0_i32_b64" => {
                let a = constant64(program, instruction, src.first()?, depth, false)?;
                Some(64 - a.count_ones())
            }
            "s_ff0_i32_b32" => {
                let a = operand_constant(program, instruction, src.first()?, depth)?;
                Some(if a == u32::MAX {
                    u32::MAX
                } else {
                    (!a).trailing_zeros()
                })
            }
            "s_ff0_i32_b64" => {
                let a = constant64(program, instruction, src.first()?, depth, false)?;
                Some(if a == u64::MAX {
                    u32::MAX
                } else {
                    (!a).trailing_zeros()
                })
            }
            "s_flbit_i32_b64" => {
                let a = constant64(program, instruction, src.first()?, depth, false)?;
                Some(if a == 0 { u32::MAX } else { a.leading_zeros() })
            }
            "s_brev_b64" => {
                let a = constant64(program, instruction, src.first()?, depth, false)?;
                let half = instruction
                    .writes
                    .iter()
                    .position(|(_, written)| *written == value)?;
                (half < 2).then(|| (a.reverse_bits() >> (32 * half)) as u32)
            }
            "s_bitset0_b64" | "s_bitset1_b64" => {
                let Fields::Sop {
                    dst: Some(Operand::Scalar { code, .. }),
                    ..
                } = &instruction.fields
                else {
                    return None;
                };
                let low = instruction.read(Reg::S(*code))?;
                let high = instruction.read(Reg::S(*code + 1))?;
                let old = u64::from(trace(program, low, depth + 1)?)
                    | u64::from(trace(program, high, depth + 1)?) << 32;
                let bit = operand_constant(program, instruction, src.first()?, depth)? & 63;
                let mask = 1u64 << bit;
                let new = if instruction.name() == "s_bitset1_b64" {
                    old | mask
                } else {
                    old & !mask
                };
                let half = instruction
                    .writes
                    .iter()
                    .position(|(_, written)| *written == value)?;
                (half < 2).then(|| (new >> (32 * half)) as u32)
            }
            _ => None,
        },
        Fields::Valu(fields) => match instruction.name() {
            "v_mov_b32" => operand_constant(program, instruction, fields.src.first()?, depth),
            "v_cvt_pknorm_u16_f32" => {
                let a = operand_constant(program, instruction, fields.src.first()?, depth)?;
                let b = operand_constant(program, instruction, fields.src.get(1)?, depth)?;
                Some(pknorm_u16(a) | pknorm_u16(b) << 16)
            }
            "v_cvt_pk_u16_u32" => {
                let a = operand_constant(program, instruction, fields.src.first()?, depth)?;
                let b = operand_constant(program, instruction, fields.src.get(1)?, depth)?;
                Some(sat_u16(a) | sat_u16(b) << 16)
            }
            "v_mad_u32_u16" => {
                let a = operand_constant(program, instruction, fields.src.first()?, depth)?;
                let b = operand_constant(program, instruction, fields.src.get(1)?, depth)?;
                let c = operand_constant(program, instruction, fields.src.get(2)?, depth)?;
                Some((a & 0xFFFF).wrapping_mul(b & 0xFFFF).wrapping_add(c))
            }
            "v_mad_i32_i16" => {
                let a = operand_constant(program, instruction, fields.src.first()?, depth)?;
                let b = operand_constant(program, instruction, fields.src.get(1)?, depth)?;
                let c = operand_constant(program, instruction, fields.src.get(2)?, depth)?;
                let product = (a as u16 as i16 as i32).wrapping_mul(b as u16 as i16 as i32);
                Some(product.wrapping_add(c as i32) as u32)
            }
            "v_add_nc_i32" => {
                let a = operand_constant(program, instruction, fields.src.first()?, depth)?;
                let b = operand_constant(program, instruction, fields.src.get(1)?, depth)?;
                Some(a.wrapping_add(b))
            }
            "v_mul_lo_i32" => {
                // Signedness only changes the operand modifiers, which this
                // tracer does not apply; the low 32 bits are the same product.
                let a = operand_constant(program, instruction, fields.src.first()?, depth)?;
                let b = operand_constant(program, instruction, fields.src.get(1)?, depth)?;
                Some(a.wrapping_mul(b))
            }
            "v_mad_i64_i32" => {
                let a = operand_constant(program, instruction, fields.src.first()?, depth)?;
                let b = operand_constant(program, instruction, fields.src.get(1)?, depth)?;
                let c = constant64(program, instruction, fields.src.get(2)?, depth, false)?;
                let product = i64::from(a as i32).wrapping_mul(i64::from(b as i32));
                let result = product.wrapping_add(c as i64) as u64;
                let half = instruction
                    .writes
                    .iter()
                    .position(|(_, written)| *written == value)?;
                (half < 2).then(|| (result >> (32 * half)) as u32)
            }
            _ => None,
        },
        _ => None,
    }
}

fn operand_constant(
    program: &Program,
    instruction: &Inst,
    operand: &Operand,
    depth: u32,
) -> Option<u32> {
    match *operand {
        Operand::Scalar {
            code: gfx10::NULL, ..
        } => Some(0),
        Operand::Literal(value) => Some(value),
        Operand::Const(code) => crate::resource::inline(code),
        Operand::Scalar { code, .. } => {
            let value = instruction.read(Reg::S(code))?;
            trace(program, value, depth + 1)
        }
        _ => None,
    }
}

/// Whether the SCC an instruction reads is set, for the compares the
/// `s_cmov_b32` and `s_cmovk_i32` fixtures use to produce both outcomes.
fn scc_constant(program: &Program, instruction: &Inst, depth: u32) -> Option<bool> {
    let scc = instruction.read(Reg::Scc)?;
    let compare = program
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .find(|candidate| candidate.write(Reg::Scc) == Some(scc))?;
    let Fields::Sop { src, .. } = &compare.fields else {
        return None;
    };
    match compare.name() {
        "s_cmp_eq_u32" => {
            let a = operand_constant(program, compare, src.first()?, depth)?;
            let b = operand_constant(program, compare, src.get(1)?, depth)?;
            Some(a == b)
        }
        _ => None,
    }
}

/// The 64-bit constant a scalar pair operand holds. Inline integers
/// sign-extend. A literal zero-extends, except as the source of the signed
/// `s_bfe_i64`, where it sign-extends as the lowering does: LLVM's AMDGPU
/// operand syntax gives a signed 64-bit operand's 32-bit literal the sign of
/// its top bit and zero-extends the unsigned forms.
fn constant64(
    program: &Program,
    instruction: &Inst,
    operand: &Operand,
    depth: u32,
    signed: bool,
) -> Option<u64> {
    match *operand {
        Operand::Scalar {
            code: gfx10::NULL, ..
        } => Some(0),
        Operand::Scalar { code, .. } => {
            let low = instruction.read(Reg::S(code))?;
            let high = instruction.read(Reg::S(code + 1))?;
            Some(
                u64::from(trace(program, low, depth + 1)?)
                    | u64::from(trace(program, high, depth + 1)?) << 32,
            )
        }
        Operand::Const(code @ 128..=208) => {
            let value = crate::resource::inline(code)?;
            Some(if code >= 193 {
                ((value as i32) as i64) as u64
            } else {
                u64::from(value)
            })
        }
        Operand::Literal(value) => Some(if signed {
            ((value as i32) as i64) as u64
        } else {
            u64::from(value)
        }),
        _ => None,
    }
}

/// D3D11.3's FLOAT -> UNORM16 for one source: NaN gives 0, the value clamps
/// to [0,1], scales by 65535, and 0.5 is added before the fraction is dropped
/// (section 3.2.3.6, the conversion AMD's GCN3 ISA names "DX Float32 to
/// UNORM16").
fn pknorm_u16(bits: u32) -> u32 {
    let f = f32::from_bits(bits);
    if f.is_nan() {
        return 0;
    }
    let c = f.clamp(0.0, 1.0);
    ((c * 65535.0 + 0.5) as u32) & 0xFFFF
}

/// `v_cvt_pk_u16_u32`: the GCN3 ISA's `uint32_to_uint16`, "Overflow clamped
/// to 0xFFFF"; the RDNA 1.0 guide names the same conversion `u32_to_u16`.
fn sat_u16(x: u32) -> u32 {
    x.min(0xFFFF)
}

/// `s_bitreplicate_b64_b32`: each source bit twice, bit i at 2i and 2i + 1.
fn bitreplicate(source: u32) -> u64 {
    let mut replicated = 0u64;
    for i in 0..32 {
        let bit = u64::from(source >> i & 1);
        replicated |= bit << (2 * i) | bit << (2 * i + 1);
    }
    replicated
}

/// `s_pack_*_b16`: the low 16 bits of the first source (its high 16 bits for
/// hh), then the low (ll) or high (lh, hh) 16 bits of the second.
fn pack(name: &str, a: u32, b: u32) -> u32 {
    let low = if name == "s_pack_hh_b32_b16" {
        a >> 16
    } else {
        a & 0xFFFF
    };
    let high = if name == "s_pack_ll_b32_b16" {
        (b & 0xFFFF) << 16
    } else {
        b & 0xFFFF_0000
    };
    low | high
}

/// `s_bfe_u32` / `s_bfe_i32`: offset in bits 4:0, width in bits 22:16.
fn bfe(field: u32, control: u32, signed: bool) -> u32 {
    let offset = control & 31;
    let width = (control >> 16) & 0x7F;
    let shifted = if signed {
        ((field as i32) >> offset) as u32
    } else {
        field >> offset
    };
    let value = if width >= 32 {
        shifted
    } else if width == 0 {
        0
    } else {
        shifted & ((1u32 << width) - 1)
    };
    if signed && (1..32).contains(&width) {
        let shift = 32 - width;
        ((value << shift) as i32 >> shift) as u32
    } else {
        value
    }
}

/// `s_bfe_u64` / `s_bfe_i64`: offset in bits 5:0, width in bits 22:16.
fn bfe64(field: u64, control: u32, signed: bool) -> u64 {
    let offset = control & 63;
    let width = (control >> 16) & 0x7F;
    let shifted = if signed {
        ((field as i64) >> offset) as u64
    } else {
        field >> offset
    };
    let value = if width >= 64 {
        shifted
    } else if width == 0 {
        0
    } else {
        shifted & ((1u64 << width) - 1)
    };
    if signed && (1..64).contains(&width) {
        let shift = 64 - width;
        (((value << shift) as i64) >> shift) as u64
    } else {
        value
    }
}

/// Whether the instruction's SCC is set, for the operations the seed
/// fixtures use.
fn scc_nonzero(program: &Program, instruction: &Inst) -> Option<bool> {
    match instruction.name() {
        "s_bfe_u32" | "s_bfe_i32" | "s_pack_ll_b32_b16" | "s_pack_lh_b32_b16"
        | "s_pack_hh_b32_b16" | "s_bcnt0_i32_b32" | "s_bcnt0_i32_b64" | "s_absdiff_i32" => {
            let destination = destination(instruction)?;
            let value = instruction.write(destination)?;
            traced_constant(program, value).map(|constant| constant != 0)
        }
        "s_bfm_b64" | "s_bfe_u64" | "s_bfe_i64" => {
            let Fields::Sop {
                dst: Some(Operand::Scalar { code, .. }),
                ..
            } = &instruction.fields
            else {
                return None;
            };
            let low = instruction.write(Reg::S(*code))?;
            let high = instruction.write(Reg::S(code + 1))?;
            let low = traced_constant(program, low)?;
            let high = traced_constant(program, high)?;
            Some((low | high) != 0)
        }
        _ => None,
    }
}
