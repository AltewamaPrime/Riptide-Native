//! `XGameUi`: the system dialogs a title opens.
//!
//! The title asks for this provider before it offers a profile card and before
//! it asks the player for typed text. Offline there is nothing to show: the
//! profile card closes at once (`S_OK`, no result data) and text entry reports
//! itself cancelled (`E_ABORT`), which the title accepts as "the player backed
//! out" and continues from. Every other slot fails with `E_NOTIMPL` through the
//! shared `missing` slot, so a run names the next call the title makes.
//!
//! Slot order follows the reference module: `IUnknown` at 0-2, the profile card
//! at `0x38`/`0x40`, and text entry at `0x88`-`0x98`. Those four are the slots
//! the title calls.
//!
//! Enabled by `RIPTIDE_XGAMEUI`; consulted from `xgameruntime`'s
//! `QueryApiImpl`, the same path the title uses.

use std::ffi::{c_char, c_void};

use super::xasync::{AsyncBlock, E_ABORT, XAsyncGetResult, XAsyncGetResultSize, finished};
use super::xgameruntime::{Guid, HRESULT, Methods, Object, S_OK, add_ref, missing};

/// The game UI provider the title asks for.
pub const PROVIDER: Guid = Guid::new(
    0xdfcd_4649,
    0x4ff8,
    0x4043,
    [0xba, 0x07, 0x35, 0xd6, 0x07, 0xdf, 0x98, 0xb0],
);

/// The interface as the 2026 title asks for it.
pub const IID_2026: Guid = Guid::new(
    0xeaf6_69df,
    0x5542,
    0x4590,
    [0x99, 0xa3, 0x8d, 0xc0, 0x61, 0xf8, 0x37, 0xcc],
);

const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

pub static OBJECT: Object = Object::new("game ui", &VTABLE);
pub const INTERFACES: &[(Guid, Guid, &Object)] = &[(PROVIDER, IID_2026, &OBJECT)];

extern "system" fn query_interface(
    this: *const Object,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a pointer.
    unsafe { *out = std::ptr::null_mut() };
    // SAFETY: the title passes a GUID; null is refused.
    let Some(iid) = (unsafe { iid.as_ref() }) else {
        return E_POINTER;
    };
    if *iid == IID_2026 || *iid == PROVIDER || *iid == IID_IUNKNOWN {
        // SAFETY: checked non-null.
        unsafe { *out = this as *mut c_void };
        return S_OK;
    }
    E_NOINTERFACE
}

/// Identity of the profile card's (empty) result.
static PROFILE: u8 = 0;

/// Identity of the text entry's failed result.
static TEXT: u8 = 0;

extern "system" fn profile_card_async(
    _: *const Object,
    block: *mut AsyncBlock,
    _user: *const c_void,
    xuid: u64,
) -> HRESULT {
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XGAMEUI profile-card first call xuid={xuid} -> closes at once");
    }
    // Nothing to show, so the card is already over when the title waits.
    finished(block, (&raw const PROFILE).cast(), S_OK)
}

extern "system" fn profile_card_result(_: *const Object, block: *mut AsyncBlock) -> HRESULT {
    // The card carries no result data, so the size check answers before the
    // identity is compared.
    XAsyncGetResult(
        block,
        (&raw const PROFILE).cast(),
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
    )
}

extern "system" fn text_entry_async(
    _: *const Object,
    block: *mut AsyncBlock,
    _title: *const c_char,
    _description: *const c_char,
    _default: *const c_char,
    _scope: u32,
    max_length: u32,
) -> HRESULT {
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XGAMEUI text-entry first call max={max_length} -> cancelled");
    }
    // There is no host dialog here: report the dismissal the title already
    // handles, rather than a failure it would report as an error.
    finished(block, (&raw const TEXT).cast(), E_ABORT)
}

extern "system" fn text_entry_size(
    _: *const Object,
    block: *mut AsyncBlock,
    out: *mut u32,
) -> HRESULT {
    let mut size = 0usize;
    let hr = XAsyncGetResultSize(block, &mut size);
    if hr < 0 {
        return hr;
    }
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: checked non-null; the caller passes room for the byte count.
    unsafe { out.write(size as u32) };
    S_OK
}

extern "system" fn text_entry_result(
    _: *const Object,
    block: *mut AsyncBlock,
    size: u32,
    buffer: *mut c_char,
    used: *mut u32,
) -> HRESULT {
    let mut written = 0usize;
    let hr = XAsyncGetResult(
        block,
        (&raw const TEXT).cast(),
        size as usize,
        buffer.cast(),
        &mut written,
    );
    if hr < 0 || used.is_null() {
        return hr;
    }
    // SAFETY: checked non-null; the caller passes room for the byte count.
    unsafe { used.write(written as u32) };
    S_OK
}

static VTABLE: Methods<20> = Methods([
    query_interface as *const (),     // 0x00 QueryInterface
    add_ref as *const (),             // 0x08 AddRef
    add_ref as *const (),             // 0x10 Release: the object is static
    missing::<3> as *const (),        // 0x18 message dialog
    missing::<4> as *const (),        // 0x20
    missing::<5> as *const (),        // 0x28 send invite
    missing::<6> as *const (),        // 0x30
    profile_card_async as *const (),  // 0x38 XGameUiShowPlayerProfileCardAsync
    profile_card_result as *const (), // 0x40 ...Result
    missing::<9> as *const (),        // 0x48 achievements
    missing::<10> as *const (),       // 0x50
    missing::<11> as *const (),       // 0x58 player picker
    missing::<12> as *const (),       // 0x60
    missing::<13> as *const (),       // 0x68
    missing::<14> as *const (),       // 0x70 error dialog
    missing::<15> as *const (),       // 0x78
    missing::<16> as *const (),       // 0x80 notification position
    text_entry_async as *const (),    // 0x88 XGameUiShowTextEntryAsync
    text_entry_size as *const (),     // 0x90 ...ResultSize
    text_entry_result as *const (),   // 0x98 ...Result
]);

#[cfg(test)]
mod tests {
    use super::*;

    type QueryInterface =
        extern "system" fn(*const Object, *const Guid, *mut *mut c_void) -> HRESULT;

    #[test]
    fn the_game_ui_interface_answers_its_own_ids_and_iunknown() {
        let query: QueryInterface = crate::hle::xgameruntime::method(&OBJECT, 0);
        for iid in [PROVIDER, IID_2026, IID_IUNKNOWN] {
            let mut out = std::ptr::dangling_mut::<c_void>();
            assert_eq!(query(&OBJECT, &iid, &mut out), S_OK, "{iid}");
            assert_eq!(out, &OBJECT as *const Object as *mut c_void, "{iid}");
        }
    }

    #[test]
    fn the_game_ui_interface_refuses_a_foreign_id_and_clears_out() {
        let query: QueryInterface = crate::hle::xgameruntime::method(&OBJECT, 0);
        let iid = Guid::new(0xdead_beef, 1, 2, [3; 8]);
        let mut out = std::ptr::dangling_mut::<c_void>();
        assert_eq!(query(&OBJECT, &iid, &mut out), E_NOINTERFACE);
        assert!(out.is_null());
    }

    #[test]
    fn the_called_slots_sit_at_the_reference_offsets() {
        assert_eq!(VTABLE.0[7], profile_card_async as *const ());
        assert_eq!(VTABLE.0[8], profile_card_result as *const ());
        assert_eq!(VTABLE.0[17], text_entry_async as *const ());
        assert_eq!(VTABLE.0[18], text_entry_size as *const ());
        assert_eq!(VTABLE.0[19], text_entry_result as *const ());
        assert_eq!(VTABLE.0[3], missing::<3> as *const ());
        assert_eq!(VTABLE.0[16], missing::<16> as *const ());
    }

    #[test]
    fn the_profile_card_completes_at_begin_with_no_result() {
        type Begin =
            extern "system" fn(*const Object, *mut AsyncBlock, *const c_void, u64) -> HRESULT;
        type Result = extern "system" fn(*const Object, *mut AsyncBlock) -> HRESULT;
        let begin: Begin = crate::hle::xgameruntime::method(&OBJECT, 7 * 8);
        let result: Result = crate::hle::xgameruntime::method(&OBJECT, 8 * 8);
        // SAFETY: an all-zero block is what the title passes for a new call.
        let mut block: AsyncBlock = unsafe { std::mem::zeroed() };

        assert_eq!(begin(&OBJECT, &mut block, std::ptr::null(), 0), S_OK);
        assert_eq!(
            crate::hle::xasync::XAsyncGetStatus(&mut block, false),
            S_OK,
            "the card is over before the title waits"
        );
        assert_eq!(
            crate::hle::xasync::XAsyncGetStatus(&mut block, true),
            S_OK,
            "the wait path agrees"
        );
        let mut size = usize::MAX;
        assert_eq!(
            crate::hle::xasync::XAsyncGetResultSize(&mut block, &mut size),
            S_OK
        );
        assert_eq!(size, 0, "the card carries no result data");
        assert_eq!(result(&OBJECT, &mut block), S_OK);
    }

    #[test]
    fn text_entry_completes_as_cancelled() {
        type Begin = extern "system" fn(
            *const Object,
            *mut AsyncBlock,
            *const c_char,
            *const c_char,
            *const c_char,
            u32,
            u32,
        ) -> HRESULT;
        type Size = extern "system" fn(*const Object, *mut AsyncBlock, *mut u32) -> HRESULT;
        let begin: Begin = crate::hle::xgameruntime::method(&OBJECT, 17 * 8);
        let size: Size = crate::hle::xgameruntime::method(&OBJECT, 18 * 8);
        // SAFETY: an all-zero block is what the title passes for a new call.
        let mut block: AsyncBlock = unsafe { std::mem::zeroed() };

        assert_eq!(
            begin(
                &OBJECT,
                &mut block,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                16
            ),
            S_OK
        );
        assert_eq!(
            crate::hle::xasync::XAsyncGetStatus(&mut block, false),
            E_ABORT,
            "a cancelled entry is E_ABORT, not a failure"
        );
        let mut bytes = u32::MAX;
        assert_eq!(
            size(&OBJECT, &mut block, &mut bytes),
            E_ABORT,
            "a cancelled entry has no size"
        );
    }

    #[test]
    fn text_entry_refuses_a_null_block() {
        type Begin = extern "system" fn(
            *const Object,
            *mut AsyncBlock,
            *const c_char,
            *const c_char,
            *const c_char,
            u32,
            u32,
        ) -> HRESULT;
        let begin: Begin = crate::hle::xgameruntime::method(&OBJECT, 17 * 8);
        assert_eq!(
            begin(
                &OBJECT,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                0
            ),
            crate::hle::xasync::E_INVALIDARG
        );
    }
}
