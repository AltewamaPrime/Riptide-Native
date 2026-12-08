//! `XSpeechSynthesizer`: the provider behind the front end's screen-narration
//! setting.
//!
//! The title asks for this provider at boot and, when it is missing, the
//! front end lists no screen-narration row at all. Serving the interface is
//! therefore the first half of the question; this module answers it with a
//! stub that reports `E_NOTIMPL` from every slot and **names the slot it is
//! called on**, so one run shows which calls the title actually makes.
//!
//! Enabled by `RIPTIDE_SPEECH`; consulted from `xgameruntime`'s `QueryApiImpl`,
//! the same path the title uses.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use super::xgameruntime::{Guid, HRESULT, Methods, Object, S_OK, add_ref};

/// The speech provider the title asks for.
pub const PROVIDER: Guid = Guid::new(
    0x3e24_1977,
    0x6237,
    0x41e9,
    [0x85, 0x59, 0x10, 0x2c, 0x2d, 0x99, 0x83, 0xf1],
);

/// The interface as this title asks for it.
pub const IID_2026: Guid = Guid::new(
    0xd722_b373,
    0x8c4d,
    0x4692,
    [0x9e, 0x51, 0xd6, 0xad, 0x9b, 0x37, 0xaa, 0x7d],
);

const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_NOTIMPL: HRESULT = 0x8000_4001_u32 as i32;
const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

pub static OBJECT: Object = Object::new("speech", &VTABLE);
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

/// One logged stub per slot. The Windows x64 ABI tolerates the unused
/// argument registers, and every slot here answers with `E_NOTIMPL`, so the
/// only thing that matters is which slot the title reached.
macro_rules! slot_stub {
    ($name:ident, $index:expr) => {
        extern "system" fn $name(_: *const Object, _a: usize, _b: usize, _c: usize) -> HRESULT {
            static SEEN: AtomicBool = AtomicBool::new(false);
            if !SEEN.swap(true, Ordering::Relaxed) {
                eprintln!("SPEECH slot {} called", $index);
            }
            E_NOTIMPL
        }
    };
}

slot_stub!(slot_3, 3);
slot_stub!(slot_4, 4);
slot_stub!(slot_5, 5);
slot_stub!(slot_6, 6);
slot_stub!(slot_7, 7);
slot_stub!(slot_8, 8);
slot_stub!(slot_9, 9);
slot_stub!(slot_10, 10);
slot_stub!(slot_11, 11);
slot_stub!(slot_12, 12);
slot_stub!(slot_13, 13);
slot_stub!(slot_14, 14);
slot_stub!(slot_15, 15);
slot_stub!(slot_16, 16);
slot_stub!(slot_17, 17);
slot_stub!(slot_18, 18);
slot_stub!(slot_19, 19);
slot_stub!(slot_20, 20);
slot_stub!(slot_21, 21);

static VTABLE: Methods<22> = Methods([
    query_interface as *const (), // 0x00 QueryInterface
    add_ref as *const (),         // 0x08 AddRef
    add_ref as *const (),         // 0x10 Release: the object is static
    slot_3 as *const (),          // 0x18 closed captions
    slot_4 as *const (),          // 0x20
    slot_5 as *const (),          // 0x28 high contrast
    slot_6 as *const (),          // 0x30 speech to text
    slot_7 as *const (),          // 0x38
    slot_8 as *const (),          // 0x40 enumerate voices
    slot_9 as *const (),          // 0x48 create
    slot_10 as *const (),         // 0x50 close
    slot_11 as *const (),         // 0x58 set default voice
    slot_12 as *const (),         // 0x60 set custom voice
    slot_13 as *const (),         // 0x68 create stream (text)
    slot_14 as *const (),         // 0x70 close stream
    slot_15 as *const (),         // 0x78 stream size
    slot_16 as *const (),         // 0x80 stream data
    slot_17 as *const (),         // 0x88 speech to text
    slot_18 as *const (),         // 0x90
    slot_19 as *const (),         // 0x98
    slot_20 as *const (),         // 0xa0
    slot_21 as *const (),         // 0xa8 create stream (SSML)
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speech_interface_answers_its_own_ids() {
        let mut out: *mut c_void = std::ptr::null_mut();
        let iid = IID_2026;
        assert_eq!(query_interface(&OBJECT, &iid, &mut out), S_OK);
        assert_eq!(out as *const Object, &OBJECT as *const Object);
        let provider = PROVIDER;
        assert_eq!(query_interface(&OBJECT, &provider, &mut out), S_OK);
    }

    #[test]
    fn the_speech_interface_refuses_a_foreign_id() {
        let mut out: *mut c_void = std::ptr::null_mut();
        let other = Guid::new(0x1111_1111, 0x2222, 0x3333, [0; 8]);
        assert_eq!(query_interface(&OBJECT, &other, &mut out), E_NOINTERFACE);
        assert!(out.is_null());
    }

    #[test]
    fn an_unimplemented_slot_reports_not_implemented() {
        let value = slot_8(&OBJECT, 0, 0, 0);
        assert_eq!(value, E_NOTIMPL);
    }
}
