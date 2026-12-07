//! The `XNetworking` provider, served offline only when `RIPTIDE_XNETWORKING`
//! is set: there is no network, so the connectivity hint says so (level None,
//! initialized) and every query that would need the network fails with
//! `ERROR_NETWORK_UNREACHABLE`. Slot order follows the reference
//! `runtime/shims/xgameruntime.cpp` (`kNetworkingVtable`, 21 slots; the
//! connectivity hint is slot 15).

use std::ffi::{c_char, c_void};

use super::xasync::{AsyncBlock, E_INVALIDARG, XAsyncGetStatus, XAsyncRun, finished};
use super::xgameruntime::{Guid, Methods, Object, add_ref, missing};

type HResult = i32;
const S_OK: HResult = 0;
const E_POINTER: HResult = 0x8000_4003_u32 as i32;
const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
/// `HRESULT_FROM_WIN32(ERROR_NETWORK_UNREACHABLE)` (1231).
const E_NETWORK_UNREACHABLE: HResult = 0x8007_04CF_u32 as i32;

const NETWORKING_CLASS: Guid = Guid::new(
    0x37e5_6907,
    0x2f10,
    0x41e8,
    [0xb7, 0x2f, 0x36, 0xed, 0xb1, 0x85, 0x33, 0x1a],
);
const NETWORKING2_IID: Guid = Guid::new(
    0xbf23_46b2,
    0x39af,
    0x4658,
    [0xb5, 0xea, 0x44, 0x71, 0x3c, 0x7e, 0x83, 0xb3],
);
const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `XNetworkingConnectivityHint`: level, cost, IANA interface type, then four
/// bools (16 bytes).
#[repr(C)]
struct ConnectivityHint {
    connectivity_level: u32,
    connectivity_cost: u32,
    iana_interface_type: u32,
    network_initialized: u8,
    approaching_data_limit: u8,
    over_data_limit: u8,
    roaming: u8,
}

/// The plausible local UDP multiplayer port when the hint is online.
const PREFERRED_UDP_PORT: u16 = 3074;

/// The preferred local UDP port for a connectivity level: `None` has no
/// network, `Local` and `Internet` expose the same plausible port.
fn port_for_level(level: u32) -> Option<u16> {
    (level > 1).then_some(PREFERRED_UDP_PORT)
}

fn port_status(level: u32) -> HResult {
    if port_for_level(level).is_some() {
        S_OK
    } else {
        E_NETWORK_UNREACHABLE
    }
}

extern "system" fn net_query_port(_: *const Object, port: *mut u16) -> HResult {
    crate::hle::census::note("XNET.Port");
    if port.is_null() {
        return E_POINTER;
    }
    let level = configured_level();
    match port_for_level(level) {
        Some(value) => {
            // SAFETY: caller passes room for the port.
            unsafe { *port = value };
            eprintln!("XNETWORK query-port level={level} -> {value}");
            S_OK
        }
        None => {
            // SAFETY: caller passes room for the port.
            unsafe { *port = 0 };
            eprintln!("XNETWORK query-port level={level} -> no network");
            E_NETWORK_UNREACHABLE
        }
    }
}

/// The offline work of `XNetworkingQueryPreferredLocalUdpMultiplayerPortAsync`:
/// an online hint completes with the preferred port; `None` completes with
/// `ERROR_NETWORK_UNREACHABLE`.
extern "system" fn port_work(_: *mut AsyncBlock) -> HResult {
    port_status(configured_level())
}

extern "system" fn net_query_port_async(_: *const Object, block: *mut AsyncBlock) -> HResult {
    crate::hle::census::note("XNET.PortAsync");
    if block.is_null() {
        return E_POINTER;
    }
    let level = configured_level();
    let hr = XAsyncRun(block, Some(port_work));
    eprintln!("XNETWORK port-async level={level} hr={hr:#010x}");
    hr
}

extern "system" fn net_query_port_result(
    _: *const Object,
    block: *mut AsyncBlock,
    port: *mut u16,
) -> HResult {
    crate::hle::census::note("XNET.PortResult");
    if block.is_null() || port.is_null() {
        return E_POINTER;
    }
    let level = configured_level();
    let preferred = port_for_level(level);
    // SAFETY: caller passes room for the port.
    unsafe { *port = preferred.unwrap_or(0) };
    let hr = XAsyncGetStatus(block, false);
    eprintln!(
        "XNETWORK port-result port={} level={level} hr={hr:#010x}",
        preferred.unwrap_or(0)
    );
    if hr < 0 && super::failure::enabled() {
        super::failure::note("XNET.PortResult", hr, crate::thunks::caller());
    }
    hr
}

extern "system" fn net_fail(_: *const Object) -> HResult {
    crate::hle::census::note("XNET.Fail");
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XNETWORK fail -> E_NETWORK_UNREACHABLE");
    }
    if super::failure::enabled() {
        super::failure::note("XNET.Fail", E_NETWORK_UNREACHABLE, crate::thunks::caller());
    }
    E_NETWORK_UNREACHABLE
}

/// The identity of the security query's result; the call always fails offline,
/// so the title never fetches one.
static SECURITY_ID: u8 = 0;

extern "system" fn net_security_async(
    _: *const Object,
    _url: *const c_char,
    block: *mut AsyncBlock,
) -> HResult {
    crate::hle::census::note("XNET.Fail");
    let hr = finished(
        block,
        std::ptr::from_ref(&SECURITY_ID).cast(),
        E_NETWORK_UNREACHABLE,
    );
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XNETWORK security-async begin hr={hr:#010x} -> E_NETWORK_UNREACHABLE");
    }
    hr
}

extern "system" fn net_connectivity_hint(_: *const Object, hint: *mut ConnectivityHint) -> HResult {
    if hint.is_null() {
        return E_POINTER;
    }
    crate::hle::census::note("XNET.Hint");
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let level = configured_level();
    crate::hle::census::sample("XNET.Hint", level as u64);
    if n == 1 || n.is_multiple_of(1000) {
        eprintln!("XNETWORK connectivity-hint n={n} -> level {level}, initialized");
    }
    // SAFETY: caller passes room for the hint.
    unsafe {
        *hint = ConnectivityHint {
            connectivity_level: level,
            connectivity_cost: 0,
            iana_interface_type: iface_type(),
            network_initialized: 1,
            approaching_data_limit: 0,
            over_data_limit: 0,
            roaming: 0,
        }
    };
    S_OK
}

/// `GameInputConnectivityLevel`: None = 1, Local = 2, Internet = 3.
fn level_for(spec: Option<&str>) -> u32 {
    match spec.map(str::to_ascii_lowercase).as_deref() {
        Some("internet") => 3,
        Some("local") => 2,
        _ => 1,
    }
}

/// `RIPTIDE_XNETWORK_IFACE=ethernet`: IANA ifType 6 (ethernetCsmacd).
fn iface_type_for(setting: Option<&str>) -> u32 {
    if setting.is_some_and(|value| value.eq_ignore_ascii_case("ethernet")) {
        6
    } else {
        0
    }
}

fn iface_type() -> u32 {
    let setting = std::env::var("RIPTIDE_XNETWORK_IFACE").ok();
    iface_type_for(setting.as_deref())
}

/// `RIPTIDE_XNETWORK_LEVEL=internet|local`; absent keeps the default None.
fn configured_level() -> u32 {
    let spec = std::env::var("RIPTIDE_XNETWORK_LEVEL").ok();
    level_for(spec.as_deref())
}

/// The token handed to the next connectivity-hint registration. The hint never
/// changes offline, so the callback is kept nowhere and can never fire.
static NEXT_HINT_TOKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// `RegisterConnectivityHintChanged`: the callback is required as in the GDK
/// API, but no token is allocated for a null callback. The offline hint never
/// changes, so the callback is not stored.
extern "system" fn net_register_hint_changed(
    _: *const Object,
    _queue: *mut c_void,
    _context: *mut c_void,
    callback: *const c_void,
    token: *mut u64,
) -> HResult {
    crate::hle::census::note("XNET.RegisterHintChanged");
    if callback.is_null() || token.is_null() {
        return E_INVALIDARG;
    }
    let value = NEXT_HINT_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // SAFETY: checked non-null.
    unsafe { *token = value };
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XNETWORK register-hint-changed first call -> token {value}");
    }
    S_OK
}

extern "system" fn net_unregister_hint_changed(_: *const Object, _token: u64, _wait: u8) -> u8 {
    crate::hle::census::note("XNET.UnregisterHintChanged");
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XNETWORK unregister-hint-changed first call -> true");
    }
    1
}

extern "system" fn query_interface(
    this: *const Object,
    iid: *const Guid,
    out: *mut *mut c_void,
) -> HResult {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a pointer.
    unsafe { *out = std::ptr::null_mut() };
    // SAFETY: the title passes a GUID; null is refused.
    let Some(iid) = (unsafe { iid.as_ref() }) else {
        return E_INVALIDARG;
    };
    if *iid == NETWORKING2_IID || *iid == NETWORKING_CLASS || *iid == IID_IUNKNOWN {
        // SAFETY: checked non-null.
        unsafe { *out = this as *mut c_void };
        return S_OK;
    }
    E_NOINTERFACE
}

pub static OBJECT: Object = Object::new("XNetworking", &VTABLE);

/// Served by `query_api_impl` only when `RIPTIDE_XNETWORKING` is set.
pub const INTERFACES: &[(Guid, Guid, &Object)] = &[(NETWORKING_CLASS, NETWORKING2_IID, &OBJECT)];

static VTABLE: Methods<21> = Methods([
    query_interface as *const (),             // 0  QueryInterface
    add_ref as *const (),                     // 1  AddRef
    add_ref as *const (),                     // 2  Release
    net_query_port as *const (),              // 3  QueryPreferredLocalUdpMultiplayerPort
    net_query_port_async as *const (),        // 4  ...Async
    net_query_port_result as *const (),       // 5  ...AsyncResult
    missing::<6> as *const (),                // 6  RegisterPortChanged
    missing::<7> as *const (),                // 7  UnregisterPortChanged
    net_security_async as *const (),          // 8  QuerySecurityInformationForUrlAsync
    net_fail as *const (),                    // 9  ...AsyncResultSize
    net_fail as *const (),                    // 10 ...AsyncResult
    net_fail as *const (),                    // 11 ...Utf16Async
    net_fail as *const (),                    // 12 ...Utf16AsyncResultSize
    net_fail as *const (),                    // 13 ...Utf16AsyncResult
    net_fail as *const (),                    // 14 VerifyServerCertificate
    net_connectivity_hint as *const (),       // 15 GetConnectivityHint
    net_register_hint_changed as *const (),   // 16 RegisterConnectivityHintChanged
    net_unregister_hint_changed as *const (), // 17 UnregisterConnectivityHintChanged
    missing::<18> as *const (),               // 18 QueryConfigurationSetting
    missing::<19> as *const (),               // 19 SetConfigurationSetting
    missing::<20> as *const (),               // 20 QueryStatistics
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_network_unreachable_hresult_is_win32_1231() {
        assert_eq!(E_NETWORK_UNREACHABLE, 0x8007_04CFu32 as i32);
    }

    #[test]
    fn the_offline_hint_says_no_connectivity_and_is_initialized() {
        let mut hint = ConnectivityHint {
            connectivity_level: 9,
            connectivity_cost: 9,
            iana_interface_type: 9,
            network_initialized: 0,
            approaching_data_limit: 1,
            over_data_limit: 1,
            roaming: 1,
        };
        assert_eq!(net_connectivity_hint(std::ptr::null(), &mut hint), S_OK);
        assert_eq!(hint.connectivity_level, 1);
        assert_eq!(hint.network_initialized, 1);
        assert_eq!(hint.over_data_limit, 0);

        let mut port = 9u16;
        assert_eq!(
            net_query_port(std::ptr::null(), &mut port),
            E_NETWORK_UNREACHABLE
        );
        assert_eq!(port, 0);
    }

    #[test]
    fn the_connectivity_level_maps_the_knob() {
        assert_eq!(level_for(None), 1);
        assert_eq!(level_for(Some("internet")), 3);
        assert_eq!(level_for(Some("local")), 2);
        assert_eq!(level_for(Some("INTERNET")), 3);
        assert_eq!(level_for(Some("bogus")), 1);
    }

    #[test]
    fn online_network_levels_have_a_preferred_port() {
        assert_eq!(port_for_level(1), None);
        assert_eq!(port_for_level(2), Some(PREFERRED_UDP_PORT));
        assert_eq!(port_for_level(3), Some(PREFERRED_UDP_PORT));
        assert_eq!(port_status(1), E_NETWORK_UNREACHABLE);
        assert_eq!(port_status(2), S_OK);
        assert_eq!(port_status(3), S_OK);
    }

    #[test]
    fn the_port_result_uses_the_same_value_as_the_async_work() {
        for level in [2, 3] {
            assert_eq!(port_for_level(level), Some(PREFERRED_UDP_PORT));
            assert_eq!(port_status(level), S_OK);
        }
    }

    #[test]
    fn the_port_async_fails_offline_and_the_result_is_zero() {
        let mut block: crate::hle::xasync::AsyncBlock = unsafe { std::mem::zeroed() };
        let hr = net_query_port_async(std::ptr::null(), &mut block);
        assert!(
            hr == S_OK || hr == E_NETWORK_UNREACHABLE,
            "port-async hr={hr:#x}"
        );
        assert_eq!(
            crate::hle::xasync::XAsyncGetStatus(&mut block, true),
            E_NETWORK_UNREACHABLE
        );
        let mut port = 9u16;
        let result = net_query_port_result(std::ptr::null(), &mut block, &mut port);
        assert_eq!(port, 0);
        assert_eq!(result, E_NETWORK_UNREACHABLE);
        assert_eq!(
            net_query_port_async(std::ptr::null(), std::ptr::null_mut()),
            E_POINTER
        );
        assert_eq!(
            net_query_port_result(std::ptr::null(), std::ptr::null_mut(), &mut port),
            E_POINTER
        );
    }

    #[test]
    fn the_security_query_async_begins_then_reports_unreachable() {
        let url = c"https://example.invalid/".as_ptr();
        let mut block: crate::hle::xasync::AsyncBlock = unsafe { std::mem::zeroed() };
        assert_eq!(
            net_security_async(std::ptr::null(), url, &mut block),
            S_OK,
            "begin is asynchronous and succeeds"
        );
        assert_eq!(
            crate::hle::xasync::XAsyncGetStatus(&mut block, true),
            E_NETWORK_UNREACHABLE
        );
        assert_eq!(
            net_security_async(std::ptr::null(), url, std::ptr::null_mut()),
            E_INVALIDARG
        );
    }

    #[test]
    fn the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged() {
        assert_eq!(VTABLE.0[8], net_security_async as *const ());
        for slot in 9..=14 {
            assert_eq!(VTABLE.0[slot], net_fail as *const (), "slot {slot}");
        }
        assert_eq!(VTABLE.0[15], net_connectivity_hint as *const ());
    }

    #[test]
    fn hint_registration_returns_a_unique_nonzero_token() {
        let callback = std::ptr::dangling::<c_void>();
        let mut first = 0u64;
        let mut second = 0u64;
        assert_eq!(
            net_register_hint_changed(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                callback,
                &mut first
            ),
            S_OK
        );
        assert_ne!(first, 0);
        assert_eq!(
            net_register_hint_changed(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                callback,
                &mut second
            ),
            S_OK
        );
        assert_ne!(second, 0);
        assert_ne!(first, second);
    }

    #[test]
    fn hint_registration_without_a_token_is_invalid() {
        let callback = std::ptr::dangling::<c_void>();
        assert_eq!(
            net_register_hint_changed(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                callback,
                std::ptr::null_mut()
            ),
            E_INVALIDARG
        );
    }

    #[test]
    fn hint_registration_without_a_callback_is_invalid() {
        let mut token = 0u64;
        assert_eq!(
            net_register_hint_changed(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
                &mut token
            ),
            E_INVALIDARG
        );
        assert_eq!(token, 0, "a rejected registration writes no token");
    }

    #[test]
    fn hint_unregistration_reports_true() {
        let callback = std::ptr::dangling::<c_void>();
        let mut token = 0u64;
        assert_eq!(
            net_register_hint_changed(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                callback,
                &mut token
            ),
            S_OK
        );
        assert_eq!(net_unregister_hint_changed(std::ptr::null(), token, 0), 1);
    }

    #[test]
    fn the_vtable_serves_the_hint_registration_slots() {
        assert_eq!(VTABLE.0[16], net_register_hint_changed as *const ());
        assert_eq!(VTABLE.0[17], net_unregister_hint_changed as *const ());
        assert_eq!(VTABLE.0[18], missing::<18> as *const ());
        assert_eq!(VTABLE.0[19], missing::<19> as *const ());
        assert_eq!(VTABLE.0[20], missing::<20> as *const ());
    }

    #[test]
    fn the_ethernet_interface_knob_is_mapped() {
        assert_eq!(iface_type_for(Some("ethernet")), 6);
        assert_eq!(iface_type_for(Some("wifi")), 0);
        assert_eq!(iface_type_for(None), 0);
    }
}
