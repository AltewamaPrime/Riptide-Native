//! `XGame` feature availability: which numbered runtime areas exist.
//!
//! A title asks this object whether an area exists before it uses it. Offline
//! the answer is fixed: true for the areas this port serves, false for the two
//! the reference omits (threads and game streaming).
//!
//! Enabled by `RIPTIDE_XFEATURES`; consulted from `xgameruntime`'s
//! `QueryApiImpl`, the same path the title uses. The interface id is the
//! provider's own, as the reference registers it.

use std::ffi::c_void;

use super::xgameruntime::{Guid, HRESULT, Methods, Object, S_OK, add_ref};

/// The feature provider the title asks for.
pub const PROVIDER: Guid = Guid::new(
    0x8836_fe87,
    0xedb9,
    0x4fe3,
    [0x8d, 0xad, 0x05, 0xf0, 0xd2, 0xcd, 0x5b, 0x40],
);

const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// Runtime areas by number, in the public feature list's order, that this port
/// serves: accessibility (0), app capture (1), async calls and providers
/// (2, 3), display (4), game (5), invites (6), game saves (7), game UI (8),
/// launcher (9), networking (10), packages (11), persistent local storage
/// (12), speech synthesis (13), store (14), system (15), task queues (16),
/// users (18), error reports (19), game events (20). Not threads (17) or
/// game streaming (21).
const AVAILABLE: [u32; 20] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20,
];

/// Whether runtime area `feature` exists here.
fn available(feature: u32) -> bool {
    AVAILABLE.contains(&feature)
}

pub static OBJECT: Object = Object::new("features", &VTABLE);
pub const INTERFACES: &[(Guid, Guid, &Object)] = &[(PROVIDER, PROVIDER, &OBJECT)];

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
    if *iid == PROVIDER || *iid == IID_IUNKNOWN {
        // SAFETY: checked non-null.
        unsafe { *out = this as *mut c_void };
        return S_OK;
    }
    E_NOINTERFACE
}

extern "system" fn is_feature_available(_: *const Object, feature: u32) -> bool {
    available(feature)
}

static VTABLE: Methods<4> = Methods([
    query_interface as *const (),      // 0x00 QueryInterface
    add_ref as *const (),              // 0x08 AddRef
    add_ref as *const (),              // 0x10 Release: the object is static
    is_feature_available as *const (), // 0x18 XGameIsFeatureAvailable
]);

#[cfg(test)]
mod tests {
    use super::*;

    type QueryInterface =
        extern "system" fn(*const Object, *const Guid, *mut *mut c_void) -> HRESULT;

    #[test]
    fn the_available_areas_are_the_reference_list() {
        assert_eq!(
            AVAILABLE,
            [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20
            ]
        );
    }

    #[test]
    fn a_served_area_is_available_and_the_omitted_ones_are_not() {
        for feature in [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20,
        ] {
            assert!(is_feature_available(&OBJECT, feature), "feature {feature}");
        }
        for feature in [17, 21, 22, 100, u32::MAX] {
            assert!(
                !is_feature_available(&OBJECT, feature),
                "feature {feature} must not be claimed"
            );
        }
    }

    #[test]
    fn the_feature_slot_answers_through_the_table() {
        type Available = extern "system" fn(*const Object, u32) -> bool;
        let slot: Available = crate::hle::xgameruntime::method(&OBJECT, 0x18);
        assert!(slot(&OBJECT, 8), "game ui is served");
        assert!(!slot(&OBJECT, 17), "threads are not");
    }

    #[test]
    fn the_feature_interface_answers_its_own_id_and_iunknown() {
        let query: QueryInterface = crate::hle::xgameruntime::method(&OBJECT, 0);
        for iid in [PROVIDER, IID_IUNKNOWN] {
            let mut out = std::ptr::dangling_mut::<c_void>();
            assert_eq!(query(&OBJECT, &iid, &mut out), S_OK, "{iid}");
            assert_eq!(out, &OBJECT as *const Object as *mut c_void, "{iid}");
        }
    }

    #[test]
    fn the_feature_interface_refuses_a_foreign_id_and_clears_out() {
        let query: QueryInterface = crate::hle::xgameruntime::method(&OBJECT, 0);
        let iid = Guid::new(0xdead_beef, 1, 2, [3; 8]);
        let mut out = std::ptr::dangling_mut::<c_void>();
        assert_eq!(query(&OBJECT, &iid, &mut out), E_NOINTERFACE);
        assert!(out.is_null());
    }
}
