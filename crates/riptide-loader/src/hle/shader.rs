//! Console shader pre-pass: keep the host from reading console-only DXIL.
//!
//! The title's shaders target `dxil-ms-xb2` and call `xbox.*` intrinsics. The
//! host accepted 48 of the 49 XboxBvhBuilder compute PSOs (run 92); the 49th
//! (`XboxBvhBuilder+0x2c1b0`, blake3 `5e68767498c57eb6`) calls
//! `xbox.TypedLoad.i32` twice, which no accepted shader uses, and the host's
//! LLVM aborts on its record. Function names are char6-encoded in the bitcode,
//! so this scans the 6-bit encoding, not raw ASCII.
//!
//! The allow list is the union of `xbox.*` intrinsics used by the 48 accepted
//! shaders (run 92, calls #00..#47). A name outside it is console-only until
//! the host is proven to accept it; the pre-pass then fails named instead of
//! handing the bitcode to the host.

/// `xbox.*` names the host accepted across the 48 successful XboxBvhBuilder
/// compute PSOs, plus the metadata kind (not an intrinsic).
pub const SUPPORTED_XBOX_INTRINSICS: &[&str] = &[
    "xbox.BFI",
    "xbox.Ballot64",
    "xbox.GetLaneID",
    "xbox.LaneSwizzle.i32",
    "xbox.MBCNT64",
    "xbox.MakeUniform.i32",
    "xbox.MakeUniform.i64",
    "xbox.Max3_F32",
    "xbox.Max3_U32",
    "xbox.Med3_F32",
    "xbox.Med3_U32",
    "xbox.Min3_F32",
    "xbox.Min3_U32",
    "xbox.ReadLane.i32",
    "xbox.S_BCNT1_U64",
    "xbox.V_ALIGNBYTE_B32",
    "xbox.V_CNDMASK_B32",
    "xbox.WaveMin_U32",
    "xbox.global_atomic_add",
    "xbox.global_atomic_fmax",
    "xbox.global_atomic_fmin",
    "xbox.global_atomic_sub",
    "xbox.global_load_dword_with_cache",
    "xbox.global_load_dwordx2_with_cache",
    "xbox.global_load_dwordx3_with_cache",
    "xbox.global_load_dwordx4_with_cache",
    "xbox.global_store_dword_with_cache",
    "xbox.global_store_dwordx3_with_cache",
    "xbox.global_store_dwordx4_with_cache",
    "xbox.s_load_dword_with_cache",
    // A metadata kind, not an intrinsic; the host reads it fine.
    "xbox.compiler.options",
];

/// Console-only intrinsics observed in a shader the host rejects, with the
/// standard DXIL name that keeps the same operands. The 49th compute PSO calls
/// `xbox.TypedLoad.i32` twice; both calls are `(i32 138, %handle, i32, i32)`,
/// the same shape as `dx.op.bufferLoad.i32`.
pub const UNSUPPORTED_XBOX_INTRINSICS: &[(&str, &str)] =
    &[("xbox.TypedLoad.i32", "dx.op.bufferLoad.i32")];

const CHAR6: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._";
const PREFIX: &str = "xbox.";
const NAME_CHARS: usize = 32;

/// The console-only name that stopped the pre-pass, and the standard DXIL name
/// that keeps the same operands when one is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleOnly {
    pub intrinsic: String,
    pub lowering: Option<&'static str>,
}

/// `Ok` means the host has accepted this bitcode's `xbox.*` set before; `Err`
/// names the first console-only name so the caller can fail by name.
pub fn pre_pass(bitcode: &[u8]) -> Result<(), ConsoleOnly> {
    let prefix = encode(PREFIX);
    let prefix_value = pack(&prefix);
    let prefix_bits = prefix.len() * 6;
    let total = bitcode.len() * 8;
    if total < prefix_bits {
        return Ok(());
    }
    let mut start = 0;
    while start + prefix_bits <= total {
        if read_bits(bitcode, start, prefix_bits) != prefix_value {
            start += 1;
            continue;
        }
        let mut name = String::from(PREFIX);
        for index in 0..NAME_CHARS {
            let at = start + prefix_bits + index * 6;
            if at + 6 > total {
                break;
            }
            name.push(CHAR6[read_bits(bitcode, at, 6) as usize] as char);
        }
        if let Some((bad, lowering)) = UNSUPPORTED_XBOX_INTRINSICS
            .iter()
            .find(|(bad, _)| name.starts_with(*bad))
        {
            return Err(ConsoleOnly {
                intrinsic: (*bad).to_string(),
                lowering: Some(*lowering),
            });
        }
        if !SUPPORTED_XBOX_INTRINSICS
            .iter()
            .any(|supported| name.starts_with(supported))
        {
            return Err(ConsoleOnly {
                intrinsic: name.chars().take(64).collect(),
                lowering: None,
            });
        }
        start += 1;
    }
    Ok(())
}

fn encode(text: &str) -> Vec<u8> {
    text.bytes()
        .map(|byte| {
            CHAR6
                .iter()
                .position(|&candidate| candidate == byte)
                .expect("char6 alphabet covers the prefix") as u8
        })
        .collect()
}

fn pack(values: &[u8]) -> u64 {
    values.iter().enumerate().fold(0, |word, (index, &value)| {
        word | (u64::from(value) << (index * 6))
    })
}

/// Reads up to 56 bits, LSB-first, from the bitstream.
fn read_bits(bitcode: &[u8], at: usize, count: usize) -> u64 {
    let byte = at / 8;
    let shift = at % 8;
    let mut window = 0u64;
    for index in 0..8 {
        if let Some(&value) = bitcode.get(byte + index) {
            window |= u64::from(value) << (index * 8);
        }
    }
    (window >> shift) & ((1u64 << count) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packs `text` as a char6 array after `prefix_bits` zero bits.
    fn blob(text: &str, prefix_bits: usize) -> Vec<u8> {
        let values = encode(text);
        let mut bits = vec![0u8; (prefix_bits + values.len() * 6).div_ceil(8) + 8];
        for (index, &value) in values.iter().enumerate() {
            for bit in 0..6 {
                if value & (1 << bit) != 0 {
                    let at = prefix_bits + index * 6 + bit;
                    bits[at / 8] |= 1 << (at % 8);
                }
            }
        }
        bits
    }

    #[test]
    fn fails_named_on_typed_load() {
        let error = pre_pass(&blob("xbox.TypedLoad.i32", 0)).unwrap_err();
        assert_eq!(error.intrinsic, "xbox.TypedLoad.i32");
        assert_eq!(error.lowering, Some("dx.op.bufferLoad.i32"));
    }

    #[test]
    fn accepts_every_observed_supported_name() {
        for name in SUPPORTED_XBOX_INTRINSICS {
            assert!(pre_pass(&blob(name, 3)).is_ok(), "{name}");
        }
    }

    #[test]
    fn accepts_the_metadata_kind() {
        assert!(pre_pass(&blob("xbox.compiler.options", 0)).is_ok());
    }

    #[test]
    fn accepts_a_blob_with_no_console_names() {
        assert!(pre_pass(b"BC\xc0\xde not a console shader").is_ok());
    }

    #[test]
    fn fails_on_an_unknown_console_name() {
        let error = pre_pass(&blob("xbox.NewThing.i32", 0)).unwrap_err();
        assert!(error.intrinsic.starts_with("xbox.NewThing.i32"));
        assert_eq!(error.lowering, None);
    }
}
