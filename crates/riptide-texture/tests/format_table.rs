//! Per-format byte-size table for the formats `format()` accepts.
//!
//! Sizes come from Microsoft's DXGI_FORMAT documentation:
//! <https://learn.microsoft.com/en-us/windows/win32/api/dxgiformat/ne-dxgiformat-dxgi_format>
//! Rows marked console-only are not in the current DXGI_FORMAT header; they are the
//! console formats this crate already supports.

use riptide_texture::{Error, Format, format};

fn check(dxgi: u32, bytes: u32, block: u32, stencil: bool, source: &str) {
    assert_eq!(
        format(dxgi),
        Ok(Format {
            bytes,
            block,
            stencil
        }),
        "{source} (DXGI format {dxgi})"
    );
}

#[test]
fn every_accepted_format_has_its_documented_size() {
    // DXGI_FORMAT_R32G32B32A32_{TYPELESS,FLOAT,UINT,SINT}: 128 bits.
    for dxgi in 1..=4 {
        check(dxgi, 16, 1, false, "R32G32B32A32");
    }

    // DXGI_FORMAT_R16G16B16A16_* and R32G32_*: 64 bits.
    for dxgi in 9..=18 {
        check(dxgi, 8, 1, false, "R16G16B16A16 / R32G32");
    }

    // R32G8X24 / D32_FLOAT_S8X24 family: 32-bit depth plane plus stencil.
    for dxgi in 19..=22 {
        check(dxgi, 4, 1, true, "R32G8X24 / D32_FLOAT_S8X24");
    }

    // R10G10B10A2, R8G8B8A8, R16G16 and R32: 32 bits.
    for dxgi in 23..=43 {
        check(dxgi, 4, 1, false, "R10G10B10A2 / R8G8B8A8 / R16G16 / R32");
    }

    // R24G8 / D24_UNORM_S8_UINT: 32-bit depth plane plus stencil.
    for dxgi in 44..=47 {
        check(dxgi, 4, 1, true, "R24G8 / D24_UNORM_S8_UINT");
    }

    // R8G8, R16, B5G6R5 and B5G5R5A1: 16 bits.
    for dxgi in 48..=59 {
        check(dxgi, 2, 1, false, "R8G8 / R16 / B5G6R5 / B5G5R5A1");
    }

    // R8 family: 8 bits.
    for dxgi in 60..=65 {
        check(dxgi, 1, 1, false, "R8");
    }

    // R9G9B9E5_SHAREDEXP: 32 bits.
    check(67, 4, 1, false, "R9G9B9E5_SHAREDEXP");

    // BC1 is 8 bytes per 4x4 block; BC2/BC3 are 16 bytes per 4x4 block.
    for dxgi in 70..=72 {
        check(dxgi, 8, 4, false, "BC1, 4x4 block, 2D");
    }
    for dxgi in 73..=78 {
        check(dxgi, 16, 4, false, "BC2/BC3, 4x4 block, 2D");
    }

    // BC4 is 8 bytes per block; BC5 is 16.
    for dxgi in 79..=81 {
        check(dxgi, 8, 4, false, "BC4, 4x4 block, 2D");
    }
    for dxgi in 82..=84 {
        check(dxgi, 16, 4, false, "BC5, 4x4 block, 2D");
    }

    // B5G6R5 and B5G5R5A1.
    for dxgi in [85, 86] {
        check(dxgi, 2, 1, false, "B5G6R5 / B5G5R5A1");
    }

    // B8G8R8A8/B8G8R8X8/R10G10B10_XR_BIAS_A2 family.
    for dxgi in 87..=93 {
        check(dxgi, 4, 1, false, "B8G8R8A8 / B8G8R8X8");
    }

    // BC6H is 16 bytes per 4x4 block; BC7 is also 16.
    for dxgi in 94..=99 {
        check(dxgi, 16, 4, false, "BC6H/BC7, 4x4 block, 2D");
    }

    // B4G4R4A4_UNORM: 16 bits.
    check(115, 2, 1, false, "B4G4R4A4_UNORM");

    // Console-only values, not in the current DXGI_FORMAT header.
    for dxgi in [116, 117] {
        check(dxgi, 4, 1, false, "console-only 4-byte format");
    }
    for dxgi in 118..=120 {
        check(dxgi, 2, 1, true, "console-only 16-bit depth/stencil");
    }

    // Sampler feedback: opaque 4-byte and 1-byte maps.
    check(189, 4, 1, false, "SAMPLER_FEEDBACK_MIN_MIP_OPAQUE");
    check(190, 1, 1, false, "SAMPLER_FEEDBACK_MIP_REGION_USED_OPAQUE");

    // A4B4G4R4_UNORM: four 4-bit channels = 16 bits.
    check(191, 2, 1, false, "A4B4G4R4_UNORM");
}

#[test]
fn formats_without_a_layout_are_unsupported() {
    for dxgi in [0, 5, 8, 66, 68, 69, 100, 114, 121, 188, 192, 1000] {
        assert!(
            matches!(format(dxgi), Err(Error::UnsupportedFormat(value)) if value == dxgi),
            "DXGI format {dxgi} should be unsupported"
        );
    }
}
