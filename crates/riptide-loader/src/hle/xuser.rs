//! The `XUser` provider, served offline only when `RIPTIDE_XUSER` is set: one
//! local user, always signed in, with a gamertag. The title's player-select
//! prompt needs a signed-in user and its gamertag (the team reference records
//! this), so without it the prompt cannot advance.
//!
//! Slot order follows the reference `runtime/shims/xgameruntime_user.cpp`
//! (`kUserVtable`, 50 slots; IUnknown at 0-2, `IXUserImpl` from slot 3). The
//! gamertag face (`IXUserGamertagImpl`) is reached through `QueryInterface`
//! with `GAMERTAG_IID`.

use std::collections::HashSet;
use std::ffi::c_char;
use std::sync::{Mutex, OnceLock};

use super::xasync::{
    AsyncBlock, E_INVALIDARG, OP_BEGIN, OP_DO_WORK, OP_GET_RESULT, ProviderData, XAsyncBegin,
    XAsyncComplete, XAsyncGetResult, XAsyncSchedule, finished,
};
use super::xgameruntime::{Guid, Methods, Object, add_ref, missing};

type HResult = i32;
const S_OK: HResult = 0;
const E_FAIL: HResult = 0x8000_4005_u32 as i32;
const E_POINTER: HResult = 0x8000_4003_u32 as i32;
const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
const E_INSUFFICIENT_BUFFER: HResult = 0x8007_007A_u32 as i32;

const XUSER_CLASS: Guid = Guid::new(
    0x01ac_d177,
    0x91f9,
    0x4763,
    [0xa3, 0x8e, 0xcc, 0xbb, 0x55, 0xce, 0x32, 0xe0],
);
const GAMERTAG_IID: Guid = Guid::new(
    0xcef4_fac0,
    0x7676,
    0x4a94,
    [0xa1, 0x19, 0x4c, 0x43, 0xf9, 0xeb, 0x5b, 0x74],
);
/// The user's devices and audio endpoints. A title asks the user object for
/// this interface and then asks which user owns a controller. Serving nothing
/// here leaves the pad owned by nobody, and the front end asks the player to
/// pick an account.
const DEVICE_IID: Guid = Guid::new(
    0x0cc6_a956,
    0xe7e1,
    0x4fdf,
    [0x93, 0x41, 0x9d, 0x5d, 0xa6, 0x49, 0xeb, 0xc8],
);
/// The documented "no such user" error.
const USER_NOT_FOUND: HResult = 0x8924_5104_u32 as i32;
const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

const XUID: u64 = 0x0009_0000_0000_0001;
const LOCAL_ID: u64 = 1;

fn gamertag() -> &'static [u8] {
    static TAG: OnceLock<Vec<u8>> = OnceLock::new();
    TAG.get_or_init(|| {
        let text = std::env::var("RIPTIDE_GAMERTAG").ok().unwrap_or_default();
        let valid =
            !text.is_empty() && text.len() <= 15 && text.bytes().all(|b| (0x20..0x7f).contains(&b));
        if valid {
            text.into_bytes()
        } else {
            b"Player".to_vec()
        }
    })
}

// ---- Handles: one allocation per add, validated by a live set ----

#[repr(C)]
struct UserHandle {
    magic: u64,
}
const HANDLE_MAGIC: u64 = 0x5553_4552_4841_4e44;

fn handles() -> &'static Mutex<HashSet<usize>> {
    static LIVE: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(HashSet::new()))
}
fn new_handle() -> *mut core::ffi::c_void {
    let raw = Box::into_raw(Box::new(UserHandle {
        magic: HANDLE_MAGIC,
    }));
    handles()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(raw as usize);
    raw as *mut core::ffi::c_void
}
fn valid(handle: *mut core::ffi::c_void) -> bool {
    !handle.is_null()
        && handles()
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .contains(&(handle as usize))
}
fn close_handle(handle: *mut core::ffi::c_void) {
    if handle.is_null() {
        return;
    }
    // The stable user is never retired: the reference keeps its single user
    // valid for the life of the process.
    if stable_user() == Some(handle) {
        return;
    }
    let removed = handles()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(&(handle as usize));
    if removed {
        // Do **not** free the allocation. The title keeps its own copy of the
        // handle in the local-player record and can hand that pointer back to
        // its allocator later; freeing it here leaves the copy dangling and the
        // allocator walks the 8-byte block as a hash node (fault at handle+0x5ec).
        // Retire validity only; eight bytes per user is a cheap leak.
        // SAFETY: we allocated it and just took it out of the live set.
        std::mem::forget(unsafe { Box::from_raw(handle as *mut UserHandle) });
    }
}

/// `RIPTIDE_USER_STABLE=1`: one handle for every add, still valid after close.
///
/// The reference implementation returns a single static user for every add, so
/// a title that adds twice gets the same handle both times and never loses it.
/// Our default allocates one per add and retires it on close, which changes the
/// identity a caller sees.
fn stable_user() -> Option<*mut core::ffi::c_void> {
    std::env::var_os("RIPTIDE_USER_STABLE")?;
    static STABLE: OnceLock<usize> = OnceLock::new();
    let raw = *STABLE.get_or_init(|| {
        let raw = Box::into_raw(Box::new(UserHandle {
            magic: HANDLE_MAGIC,
        }));
        handles()
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(raw as usize);
        raw as usize
    });
    Some(raw as *mut core::ffi::c_void)
}

/// The handle an add or a duplicate hands out.
fn user_handle() -> *mut core::ffi::c_void {
    stable_user().unwrap_or_else(new_handle)
}

// ---- XUserAddAsync: complete through XAsync with a new handle ----

static ADD_IDENTITY: u8 = 0;
fn add_identity() -> *const core::ffi::c_void {
    &ADD_IDENTITY as *const u8 as *const core::ffi::c_void
}

extern "system" fn add_provider(op: u32, data: *const ProviderData) -> HResult {
    static PROBED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if PROBED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 8 {
        eprintln!("XUSER add-provider op={op}");
    }
    // SAFETY: the runtime passes valid provider data.
    let data = unsafe { &*data };
    // `RIPTIDE_USER_SYNC=1`: complete at BEGIN, as the reference does, so the
    // add is already finished when the caller returns. Otherwise the completion
    // runs on a worker after the schedule.
    let sync = std::env::var_os("RIPTIDE_USER_SYNC").is_some();
    match op {
        OP_BEGIN if sync => {
            // `RIPTIDE_USER_NONE=1`: complete the add as "no user", which is
            // what the reference provider effectively does (it never hands one
            // out and never calls back). A title with no user takes its offline
            // player path instead of the account picker.
            let status = if std::env::var_os("RIPTIDE_USER_NONE").is_some() {
                USER_NOT_FOUND
            } else {
                S_OK
            };
            XAsyncComplete(
                data.block,
                status,
                std::mem::size_of::<*mut core::ffi::c_void>(),
            );
            status
        }
        OP_BEGIN => XAsyncSchedule(data.block, 0),
        OP_DO_WORK => {
            let status = if std::env::var_os("RIPTIDE_USER_NONE").is_some() {
                USER_NOT_FOUND
            } else {
                S_OK
            };
            XAsyncComplete(
                data.block,
                status,
                std::mem::size_of::<*mut core::ffi::c_void>(),
            );
            status
        }
        OP_GET_RESULT => {
            if data.buffer.is_null()
                || data.buffer_size < std::mem::size_of::<*mut core::ffi::c_void>()
            {
                return E_INVALIDARG;
            }
            // SAFETY: checked the buffer holds one pointer.
            unsafe { *(data.buffer as *mut *mut core::ffi::c_void) = user_handle() };
            S_OK
        }
        _ => S_OK,
    }
}

// ---- IXUserImpl slots ----

extern "system" fn user_duplicate(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    out: *mut *mut core::ffi::c_void,
) -> HResult {
    slot_seen(3, "duplicate");
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a pointer.
    unsafe { *out = std::ptr::null_mut() };
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null.
    unsafe { *out = user_handle() };
    S_OK
}

extern "system" fn user_close(_: *const Object, handle: *mut core::ffi::c_void) {
    close_handle(handle);
}

extern "system" fn user_compare(
    _: *const Object,
    a: *mut core::ffi::c_void,
    b: *mut core::ffi::c_void,
) -> i32 {
    slot_seen(2, "compare");
    let (va, vb) = (valid(a), valid(b));
    if va && vb {
        0
    } else if va {
        1
    } else if vb {
        -1
    } else if a == b {
        0
    } else if (a as usize) < (b as usize) {
        -1
    } else {
        1
    }
}

extern "system" fn user_max_users(_: *const Object, out: *mut u32) -> HResult {
    slot_seen(7, "max-users");
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a u32.
    unsafe { *out = 1 };
    S_OK
}

/// Read a word only when the page is committed and readable, so a probe can
/// never fault inside the title's address space.
fn read_word_is_safe(address: usize) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
    };
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
    // SAFETY: a plain query of our own process address space.
    let queried = unsafe { VirtualQuery(address as *const _, &mut info, size) };
    queried != 0 && info.State == MEM_COMMIT && info.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
}

/// Log the first eight calls of a provider slot, so a run shows which user API
/// the title actually consults instead of which ones we assume it does.
fn slot_seen(slot: usize, name: &'static str) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTS: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
    let n = COUNTS[slot].fetch_add(1, Ordering::Relaxed);
    if n < 8 {
        eprintln!("XUSER slot {name} n={n}");
    }
}

/// A slot that answers `E_FAIL`, but says so the first time: the token slots
/// are stubs, and a title that retries them would look like a state loop with
/// nothing in the log to explain it.
fn token_slot(what: &'static str) -> HResult {
    use std::sync::atomic::{AtomicBool, Ordering};
    static SEEN: [AtomicBool; 3] = [
        AtomicBool::new(false),
        AtomicBool::new(false),
        AtomicBool::new(false),
    ];
    let index = match what {
        "GetTokenAndSignature" => 0,
        "GetTokenAndSignatureUtf16" => 1,
        _ => 2,
    };
    if !SEEN[index].swap(true, Ordering::Relaxed) {
        eprintln!("XUSER {what} called -> E_FAIL (unimplemented)");
    }
    E_FAIL
}

extern "system" fn token_and_signature(_: *const Object, _: usize, _: usize) -> HResult {
    token_slot("GetTokenAndSignature")
}

extern "system" fn token_and_signature_utf16(_: *const Object, _: usize, _: usize) -> HResult {
    token_slot("GetTokenAndSignatureUtf16")
}

extern "system" fn msa_token(_: *const Object, _: usize, _: usize) -> HResult {
    token_slot("GetMsaTokenSilently")
}

extern "system" fn user_add_async(
    _: *const Object,
    options: u32,
    block: *mut AsyncBlock,
) -> HResult {
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        // `options` says whether the title asked the platform to show its own
        // account picker; the value distinguishes "silent" from "with UI".
        eprintln!("XUSER add-async first call -> offline user options={options:#x}");
    }
    if block.is_null() {
        return E_POINTER;
    }
    let hr = XAsyncBegin(
        block,
        std::ptr::null_mut(),
        add_identity(),
        c"XUserAddAsync".as_ptr().cast(),
        Some(add_provider),
    );
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER add-async begin hr={hr:#x}");
    }
    hr
}

extern "system" fn user_add_result(
    _: *const Object,
    block: *mut AsyncBlock,
    out: *mut *mut core::ffi::c_void,
) -> HResult {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a pointer.
    unsafe { *out = std::ptr::null_mut() };
    let hr = XAsyncGetResult(
        block,
        add_identity(),
        std::mem::size_of::<*mut core::ffi::c_void>(),
        out.cast(),
        std::ptr::null_mut(),
    );
    // Event delivery is deferred to `deliver_user_change` on a frame tick: the
    // title's manager takes a lock around this call and dispatching from here
    // deadlocks or races.
    // Diagnostic only: the arrival path that stores the handle in the local
    // player slot does not run for us, so the picker never draws a PLAYER row.
    // Remember the handle; `shim_player_slot` re-asserts it every frame because
    // the title initialises the slot after the add and would otherwise clear it.
    if hr >= 0 && std::env::var_os("RIPTIDE_PLAYER_SHIM").is_some() {
        // SAFETY: `out` was filled with one handle by the result above.
        let user = unsafe { *(out as *const usize) };
        SHIM_USER.store(user, std::sync::atomic::Ordering::Relaxed);
        static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
        if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("PLAYER-SHIM user={user:#x}");
        }
    }
    // Remember the handle for the change delivery, which must not run inside an
    // xgameruntime call: the title's manager takes a lock there and the callback
    // would deadlock or race. `deliver_user_change` runs from a frame tick.
    if hr >= 0 {
        // SAFETY: `out` was filled with one handle by the result above.
        let user = unsafe { *(out as *const usize) };
        PENDING_USER.store(user, std::sync::atomic::Ordering::Relaxed);
    }
    static RESULT_LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !RESULT_LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        // SAFETY: `out` holds one handle when `hr >= 0`, and the pointer itself
        // is valid either way.
        let user = unsafe { *(out as *const usize) };
        eprintln!("XUSER add-result hr={hr:#x} user={user:#x}");
    }
    hr
}

static PENDING_USER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static DELIVERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Deliver the signed-in change event once, from a frame tick rather than from
/// inside an xgameruntime call. Event 0 (SignedInAgain) inserts the handle into
/// a local-player slot; event 2 (SignedOut) destroys it.
pub fn deliver_user_change(frame: u64) {
    // DIAGNOSTIC ONLY: `RIPTIDE_SIGNIN_MODE=0` writes the title's mode global
    // once, at frame 60, to prove whether that one value gates the account row.
    // It bypasses the title's own state machine and must never be a shipped
    // behaviour; the fix has to make the title publish this value itself.
    if let Some(value) = std::env::var("RIPTIDE_SIGNIN_MODE")
        .ok()
        .and_then(|text| text.parse::<u32>().ok())
    {
        static PAINTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if frame >= 60
            && let Some(base) = crate::boot::main_base()
            && !PAINTED.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            // SAFETY: a fixed .data dword in the mapped title image.
            unsafe { *((base + 0x6c31b50) as *mut u32) = value };
            eprintln!("SIGNIN-MODE diagnostic: wrote {value} to the mode at frame {frame}");
        }
    }
    // DIAGNOSTIC ONLY: `RIPTIDE_SIGNIN_WORD=0x42` writes the per-mode sign-in
    // word once, after the mode diagnostic, to prove whether its bit 1 is the
    // last gate before the account row. Not a shipped behaviour.
    if let Ok(text) = std::env::var("RIPTIDE_SIGNIN_WORD") {
        let text = text.trim_start_matches("0x");
        if let Ok(value) = u32::from_str_radix(text, 16) {
            static WORD_DONE: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if frame >= 61
                && let Some(base) = crate::boot::main_base()
                && !WORD_DONE.swap(true, std::sync::atomic::Ordering::Relaxed)
            {
                // SAFETY: fixed .data globals in the mapped title image.
                let mode = unsafe { *((base + 0x6c31b50) as *const u32) };
                let index = (mode & 3) as usize;
                let slot = base + 0x98482b8 + index * 0x150 + 0x144;
                // SAFETY: the word array is four 0x150-byte blocks.
                unsafe { *(slot as *mut u32) = value };
                eprintln!(
                    "SIGNIN-WORD diagnostic: wrote {value:#x} at mode {mode:#x} at frame {frame}"
                );
            }
        }
    }
    // DIAGNOSTIC ONLY: `RIPTIDE_SIGNIN_NAME=Player` writes the platform user
    // state's inline name (0x98489c8 + 0xa4), which only the publish writes.
    // It completes the end-to-end proof that mode + word bit 1 + name are the
    // three values the row needs; it is not a shipped behaviour.
    if let Ok(name) = std::env::var("RIPTIDE_SIGNIN_NAME") {
        static NAME_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if frame >= 62
            && let Some(base) = crate::boot::main_base()
            && !NAME_DONE.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            let bytes = name.as_bytes();
            let room = 0x40usize;
            if bytes.len() < room {
                // SAFETY: the name buffer is inside the fixed state object; its
                // has-name flag is the byte at +0xba (0x98489c8 + 0xba), which
                // 0x3dca160 returns directly.
                unsafe {
                    let at = (base + 0x9848a6c) as *mut u8;
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len());
                    *at.add(bytes.len()) = 0;
                    *((base + 0x9848a82) as *mut u8) = 1;
                }
                eprintln!(
                    "SIGNIN-NAME diagnostic: wrote {name:?} and the has-name flag at frame {frame}"
                );
            }
        }
    }
    // Off unless asked for: invoking the title's change callback crashes inside
    // its user manager when it is called early. `RIPTIDE_USER_EVENT_AT` sets the
    // first frame that may deliver it (default 300), so the manager is up.
    if std::env::var_os("RIPTIDE_USER_EVENT").is_none() {
        return;
    }
    let at = std::env::var("RIPTIDE_USER_EVENT_AT")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(300);
    if frame < at {
        return;
    }
    let user = PENDING_USER.load(std::sync::atomic::Ordering::Relaxed);
    if user == 0 || DELIVERED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let callback = CHANGE_CALLBACK.load(std::sync::atomic::Ordering::Relaxed);
    let queue = CHANGE_QUEUE.load(std::sync::atomic::Ordering::Relaxed);
    if callback == 0 {
        return;
    }
    // The platform delivers this on the queue the title registered, not on the
    // caller's thread. Without a queue we refuse rather than fault inside the
    // title's handler on the wrong thread.
    if queue == 0 {
        eprintln!("XUSER change event skipped: no queue was registered");
        return;
    }
    /// Runs on the queue's thread and calls the title's handler with the
    /// platform calling convention: (user, event 0 = signed in, context).
    extern "system" fn deliver(_: *mut core::ffi::c_void) {
        let mut user = crate::hle::xuser::PENDING_USER.load(std::sync::atomic::Ordering::Relaxed);
        // The title's own player manager stores the handle it accepted; carry
        // that one, since the handler may compare against the stored value.
        if let Some(base) = crate::boot::main_base() {
            // SAFETY: the slot is a fixed .data object in the mapped title.
            let stored = unsafe {
                let slot = (base + 0x9ab3020 + 0x2a8 + 8) as *const usize;
                if read_word_is_safe(slot as usize) {
                    *(slot)
                } else {
                    0
                }
            };
            eprintln!("XUSER change event handles pending={user:#x} stored={stored:#x}");
            if stored != 0 {
                user = stored;
            }
        }
        let callback =
            crate::hle::xuser::CHANGE_CALLBACK.load(std::sync::atomic::Ordering::Relaxed);
        let context = crate::hle::xuser::CHANGE_CONTEXT.load(std::sync::atomic::Ordering::Relaxed);
        if callback == 0 {
            return;
        }
        // The title's callback is `(context, user, event)`: it uses rcx as
        // `this` (locking [this+0x5d0]) and switches on r8d, while edx is
        // ignored. Calling it as (user, event, context) put a pointer into r8d,
        // so no event case matched and the delivery was a silent no-op; the
        // frame-tick variant locked user+0x5d0 and faulted.
        let event = std::env::var("RIPTIDE_USER_EVENT_VALUE")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        let notify: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, u32) =
            unsafe { std::mem::transmute(callback) };
        unsafe {
            notify(
                context as *mut core::ffi::c_void,
                user as *mut core::ffi::c_void,
                event,
            )
        };
        eprintln!("XUSER change event delivered context={context:#x} user={user:#x} event={event}");
    }
    let hr = crate::hle::xasync::submit_on_queue(
        queue as *const crate::hle::xasync::Queue,
        1,
        0,
        deliver as *const () as usize,
    );
    eprintln!("XUSER change event queued hr={hr:#010x} queue={queue:#x}");
}

static SHIM_USER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Diagnostic: with `RIPTIDE_PLAYER_SHIM=1`, keep the user handle in local
/// player slot 0. The picker builds a row only for a slot whose handle is
/// non-zero, and the title's own arrival path never stores it for us.
pub fn shim_player_slot() {
    if std::env::var_os("RIPTIDE_PLAYER_SHIM").is_none() {
        return;
    }
    let user = SHIM_USER.load(std::sync::atomic::Ordering::Relaxed);
    if user == 0 {
        return;
    }
    let Some(base) = crate::boot::main_base() else {
        return;
    };
    // SAFETY: the slot is a fixed .data object in the mapped title image; the
    // fields written are the ones the arrival path writes.
    unsafe {
        let slot = base + 0x9ab3020 + 0x2a8;
        std::ptr::write_volatile((slot + 8) as *mut u64, user as u64);
        std::ptr::write_volatile((slot + 0x10) as *mut u64, 1u64);
        // A picker slot exists when it holds an XUser handle (+8) **or** a
        // device count (+0x24); the earlier shim wrote only the handle.
        std::ptr::write_volatile((slot + 0x24) as *mut u32, 1u32);
        std::ptr::write_volatile((slot + 0x9c) as *mut u32, 0x101);
    }
}

extern "system" fn user_get_local_id(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    out: *mut u64,
) -> HResult {
    slot_seen(1, "local-id");
    if out.is_null() {
        return E_POINTER;
    }
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // SAFETY: caller passes room for the id.
    unsafe { *out = LOCAL_ID };
    S_OK
}

extern "system" fn user_find_by_local_id(
    _: *const Object,
    id: u64,
    out: *mut *mut core::ffi::c_void,
) -> HResult {
    slot_seen(4, "find-local");
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a pointer.
    unsafe { *out = std::ptr::null_mut() };
    // The user service keys its player records by the id it asks for; logging
    // the request shows whether it enumerates from 0 (we serve LOCAL_ID = 1).
    static FBL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seen = FBL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if seen < 12 {
        eprintln!("XUSER find-by-local-id id={id} match={}", id == LOCAL_ID);
    }
    if id != LOCAL_ID {
        return E_FAIL;
    }
    // SAFETY: checked non-null.
    unsafe { *out = user_handle() };
    S_OK
}

extern "system" fn user_get_id(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    out: *mut u64,
) -> HResult {
    if out.is_null() {
        return E_POINTER;
    }
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // SAFETY: caller passes room for the id.
    unsafe { *out = XUID };
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER get-id first call");
    }
    S_OK
}

extern "system" fn user_find_by_id(
    _: *const Object,
    id: u64,
    out: *mut *mut core::ffi::c_void,
) -> HResult {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a pointer.
    unsafe { *out = std::ptr::null_mut() };
    if id != XUID {
        return E_FAIL;
    }
    // SAFETY: checked non-null.
    unsafe { *out = user_handle() };
    S_OK
}

extern "system" fn user_is_guest(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    out: *mut u8,
) -> HResult {
    slot_seen(5, "is-guest");
    if out.is_null() {
        return E_POINTER;
    }
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // SAFETY: caller passes room for a bool.
    unsafe { *out = 0 };
    S_OK
}

extern "system" fn user_state(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    out: *mut u32,
) -> HResult {
    slot_seen(0, "state");
    if out.is_null() {
        return E_POINTER;
    }
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // The GDK's `XUserState`: 0 is signed in. `RIPTIDE_USER_STATE` overrides it
    // for the sign-in-state experiments (1 signed in to Live, 2 signed in
    // locally) without a rebuild per value.
    let state = std::env::var("RIPTIDE_USER_STATE")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    // SAFETY: caller passes room for the enum.
    unsafe { *out = state };
    crate::hle::census::note("XUserGetState");
    crate::hle::census::sample("XUserGetState", u64::from(state));
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER get-state first call -> {state}");
    }
    S_OK
}

extern "system" fn user_age_group(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    out: *mut u32,
) -> HResult {
    if out.is_null() {
        return E_POINTER;
    }
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // SAFETY: caller passes room for the enum. Adult = 3.
    unsafe { *out = 3 };
    S_OK
}

extern "system" fn user_check_privilege(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    _options: u32,
    _privilege: u32,
    has: *mut u8,
    reason: *mut u32,
) -> HResult {
    slot_seen(6, "privilege");
    if has.is_null() {
        return E_POINTER;
    }
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // SAFETY: caller passes room for the bool.
    unsafe { *has = 1 };
    if !reason.is_null() {
        // SAFETY: caller passes room for the reason. None = 0.
        unsafe { *reason = 0 };
    }
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER check-privilege first call -> granted");
    }
    S_OK
}

/// Identity of the privilege grant's result. The call always grants and carries
/// no result data, so the result has a size of zero.
static PRIVILEGE_ID: u8 = 0;
fn privilege_identity() -> *const core::ffi::c_void {
    &PRIVILEGE_ID as *const u8 as *const core::ffi::c_void
}

extern "system" fn user_resolve_privilege_async(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    _options: u32,
    _privilege: u32,
    block: *mut AsyncBlock,
) -> HResult {
    if block.is_null() || !valid(handle) {
        return E_INVALIDARG;
    }
    // Consistent with `user_check_privilege`: every privilege is granted, and
    // the UI path completes at once with no result data.
    let hr = finished(block, privilege_identity(), S_OK);
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER resolve-privilege-with-ui first call -> granted, begin hr={hr:#010x}");
    }
    hr
}

extern "system" fn user_resolve_privilege_result(
    _: *const Object,
    block: *mut AsyncBlock,
) -> HResult {
    // `XAsyncGetResult` returns a zero-size result before it checks the
    // identity, so this names the begin's identity for symmetry.
    XAsyncGetResult(
        block,
        privilege_identity(),
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
    )
}

extern "system" fn user_is_store_user(_: *const Object, _handle: *mut core::ffi::c_void) -> u8 {
    1
}

static CHANGE_CALLBACK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CHANGE_QUEUE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CHANGE_CONTEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

extern "system" fn user_register_change(
    _: *const Object,
    queue: *mut core::ffi::c_void,
    context: *mut core::ffi::c_void,
    callback: *const core::ffi::c_void,
    token: *mut u64,
) -> HResult {
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if callback.is_null() || token.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for the registration token.
    unsafe { *token = 1 };
    // Keep the callback so the user's arrival can be announced. The front end
    // builds its player list at boot; without a change event it never learns
    // that the local player appeared, and the picker keeps its empty row.
    CHANGE_CALLBACK.store(callback as usize, std::sync::atomic::Ordering::Relaxed);
    CHANGE_QUEUE.store(queue as usize, std::sync::atomic::Ordering::Relaxed);
    CHANGE_CONTEXT.store(context as usize, std::sync::atomic::Ordering::Relaxed);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!(
            "XUSER register-for-change first call -> token 1, callback={callback:p} context={context:p}"
        );
    }
    S_OK
}

extern "system" fn user_unregister_change(_: *const Object, _token: u64, _wait: u8) -> u8 {
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER unregister-for-change first call -> true");
    }
    1
}

extern "system" fn fail(_: *const Object) -> HResult {
    E_FAIL
}

extern "system" fn signout_present(_: *const Object) -> u64 {
    0
}

// ---- IXUserGamertagImpl slot 3 ----

extern "system" fn user_get_gamertag(
    _: *const Object,
    handle: *mut core::ffi::c_void,
    component: u32,
    size: usize,
    out: *mut c_char,
    used: *mut usize,
) -> HResult {
    // Log at the entry: a call refused for an invalid handle must still show.
    static GAMERTAG_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = GAMERTAG_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if call < 8 {
        eprintln!(
            "XUSER get-gamertag call n={call} handle={handle:p} component={component} size={size} valid={}",
            valid(handle)
        );
    }
    // `gamertagUsed` is `_Out_opt_`: the title's provider fill passes null
    // (`+0x3db1225`, a 21-byte buffer) and still expects the tag.
    if !valid(handle) {
        return E_INVALIDARG;
    }
    // Component 2 is the modern suffix, which this offline user has none of:
    // a single NUL. Components 0 (classic), 1 (modern) and 3 (unique modern)
    // all carry the tag.
    let tag: &[u8] = if component == 2 { &[] } else { gamertag() };
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER get-gamertag first call");
    }
    let needed = tag.len() + 1;
    if !used.is_null() {
        // SAFETY: checked non-null; the caller passes room for the size.
        unsafe { *used = needed };
    }
    if out.is_null() {
        return if used.is_null() { E_POINTER } else { S_OK };
    }
    if size < needed {
        return E_INSUFFICIENT_BUFFER;
    }
    // SAFETY: the caller's buffer holds `size` bytes and size >= needed.
    unsafe {
        std::ptr::copy_nonoverlapping(tag.as_ptr().cast::<c_char>(), out, tag.len());
        *out.add(tag.len()) = 0;
    }
    S_OK
}

// ---- Device association ----

/// `RIPTIDE_USER_DEVICE=1` binds the pad to the signed-in user. Off by default:
/// the reference refuses (`USER_NOT_FOUND`) and this title never asks for the
/// interface, so the association stays an opt-in experiment.
fn device_association_enabled() -> bool {
    std::env::var_os("RIPTIDE_USER_DEVICE").is_some()
}

fn find_for_device_for(enabled: bool, _device: usize, out: *mut *mut core::ffi::c_void) -> HResult {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller passes room for a pointer.
    unsafe { *out = std::ptr::null_mut() };
    if !enabled {
        return USER_NOT_FOUND;
    }
    // One controller, one signed-in user: the console binds the pad to the
    // profile that is signed in, which is the only user this provider serves.
    let handle = user_handle();
    if !valid(handle) {
        return USER_NOT_FOUND;
    }
    // SAFETY: checked non-null.
    unsafe { *out = handle };
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("XUSER find-for-device first call -> signed-in user");
    }
    S_OK
}

extern "system" fn find_for_device(
    _: *const Object,
    device: *mut core::ffi::c_void,
    out: *mut *mut core::ffi::c_void,
) -> HResult {
    find_for_device_for(device_association_enabled(), device as usize, out)
}

// ---- Objects and interfaces ----

extern "system" fn query_interface(
    this: *const Object,
    iid: *const Guid,
    out: *mut *mut core::ffi::c_void,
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
    if *iid == DEVICE_IID {
        // SAFETY: checked non-null.
        unsafe { *out = &DEVICE_OBJECT as *const Object as *mut core::ffi::c_void };
        return S_OK;
    }
    if *iid == GAMERTAG_IID {
        // SAFETY: checked non-null.
        unsafe { *out = &GAMERTAG_OBJECT as *const Object as *mut core::ffi::c_void };
        return S_OK;
    }
    if *iid == XUSER_CLASS || *iid == IID_IUNKNOWN {
        // SAFETY: checked non-null.
        unsafe { *out = this as *mut core::ffi::c_void };
        return S_OK;
    }
    E_NOINTERFACE
}

pub static OBJECT: Object = Object::new("XUser", &VTABLE);
pub static GAMERTAG_OBJECT: Object = Object::new("XUser gamertag", &GAMERTAG_VTABLE);
pub static DEVICE_OBJECT: Object = Object::new("XUser device", &DEVICE_VTABLE);

static DEVICE_VTABLE: Methods<4> = Methods([
    query_interface as *const (),
    add_ref as *const (),
    add_ref as *const (),
    find_for_device as *const (), // 0x18 XUserFindForDevice
]);

/// `(provider, interface, object)`; served by `query_api_impl` only when
/// `RIPTIDE_XUSER` is set.
pub const INTERFACES: &[(Guid, Guid, &Object)] = &[
    (XUSER_CLASS, XUSER_CLASS, &OBJECT),
    (XUSER_CLASS, GAMERTAG_IID, &GAMERTAG_OBJECT),
    (XUSER_CLASS, DEVICE_IID, &DEVICE_OBJECT),
];

static GAMERTAG_VTABLE: Methods<4> = Methods([
    query_interface as *const (),
    add_ref as *const (),
    add_ref as *const (),
    user_get_gamertag as *const (),
]);

static VTABLE: Methods<50> = Methods([
    query_interface as *const (),       // 0  QueryInterface
    add_ref as *const (),               // 1  AddRef
    add_ref as *const (),               // 2  Release (static)
    user_duplicate as *const (),        // 3  XUserDuplicateHandle
    user_close as *const (),            // 4  XUserCloseHandle
    user_compare as *const (),          // 5  XUserCompare
    user_max_users as *const (),        // 6  XUserGetMaxUsers
    user_add_async as *const (),        // 7  XUserAddAsync
    user_add_result as *const (),       // 8  XUserAddResult
    user_get_local_id as *const (),     // 9  XUserGetLocalId
    user_find_by_local_id as *const (), // 10 XUserFindUserByLocalId
    user_get_id as *const (),           // 11 XUserGetId
    user_find_by_id as *const (),       // 12 XUserFindUserById
    user_is_guest as *const (),         // 13 XUserGetIsGuest
    user_state as *const (),            // 14 XUserGetState
    // The older gamertag slot: the reference serves the modern getter here
    // (component, size, buffer, used), and a title that uses this slot instead
    // of the separate gamertag interface otherwise gets E_NOTIMPL and no name.
    user_get_gamertag as *const (), // 15 XUserGetGamertag (older slot)
    fail as *const (),              // 16 XUserGetGamerPictureAsync
    fail as *const (),              // 17 ...ResultSize
    fail as *const (),              // 18 ...Result
    user_age_group as *const (),    // 19 XUserGetAgeGroup
    user_check_privilege as *const (), // 20 XUserCheckPrivilege
    user_resolve_privilege_async as *const (), // 21 XUserResolvePrivilegeWithUiAsync
    user_resolve_privilege_result as *const (), // 22 ...Result
    token_and_signature as *const (), // 23 XUserGetTokenAndSignatureAsync
    fail as *const (),              // 24 ...ResultSize
    fail as *const (),              // 25 ...Result
    token_and_signature_utf16 as *const (), // 26 ...Utf16Async
    fail as *const (),              // 27 ...Utf16ResultSize
    fail as *const (),              // 28 ...Utf16Result
    fail as *const (),              // 29 XUserResolveIssueWithUiAsync
    fail as *const (),              // 30 ...Result
    fail as *const (),              // 31 ...Utf16Async
    fail as *const (),              // 32 ...Utf16Result
    user_register_change as *const (), // 33 XUserRegisterForChangeEvent
    user_unregister_change as *const (), // 34 XUserUnregisterForChangeEvent
    missing::<35> as *const (),     // 35 XUserGetSignOutDeferral
    missing::<36> as *const (),     // 36 XUserCloseSignOutDeferralHandle
    missing::<37> as *const (),     // 37 XUserAddByIdWithUiAsync (2)
    missing::<38> as *const (),     // 38 ...Result (2)
    msa_token as *const (),         // 39 XUserGetMsaTokenSilentlyAsync (3)
    fail as *const (),              // 40 ...Result (3)
    fail as *const (),              // 41 ...ResultSize (3)
    user_is_store_user as *const (), // 42 XUserIsStoreUser (4)
    fail as *const (),              // 43 PC remote connect (5)
    fail as *const (),              // 44 PC remote connect (5)
    fail as *const (),              // 45 PC spop (5)
    fail as *const (),              // 46 PC spop (5)
    signout_present as *const (),   // 47 XUserIsSignOutPresent (6)
    missing::<48> as *const (),     // 48 XUserSignOutAsync (6)
    missing::<49> as *const (),     // 49 XUserSignOutResult (6)
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offline_user_answers_the_essential_slots() {
        let handle = new_handle();
        assert!(valid(handle));

        let mut id = 0u64;
        assert_eq!(user_get_id(std::ptr::null(), handle, &mut id), S_OK);
        assert_eq!(id, XUID);

        let mut local = 0u64;
        assert_eq!(
            user_get_local_id(std::ptr::null(), handle, &mut local),
            S_OK
        );
        assert_eq!(local, LOCAL_ID);

        let mut state = 9u32;
        assert_eq!(user_state(std::ptr::null(), handle, &mut state), S_OK);
        assert_eq!(state, 0);

        let mut guest = 9u8;
        assert_eq!(user_is_guest(std::ptr::null(), handle, &mut guest), S_OK);
        assert_eq!(guest, 0);

        let mut age = 9u32;
        assert_eq!(user_age_group(std::ptr::null(), handle, &mut age), S_OK);
        assert_eq!(age, 3);

        let mut has = 0u8;
        let mut reason = 9u32;
        assert_eq!(
            user_check_privilege(std::ptr::null(), handle, 0, 0, &mut has, &mut reason),
            S_OK
        );
        assert_eq!((has, reason), (1, 0));

        let mut tag = [0 as c_char; 15];
        let mut used = 0usize;
        assert_eq!(
            user_get_gamertag(
                std::ptr::null(),
                handle,
                0,
                tag.len(),
                tag.as_mut_ptr(),
                &mut used
            ),
            S_OK
        );
        assert!(used >= 2);

        let mut dup: *mut core::ffi::c_void = std::ptr::null_mut();
        assert_eq!(user_duplicate(std::ptr::null(), handle, &mut dup), S_OK);
        assert!(valid(dup));
        assert_eq!(user_compare(std::ptr::null(), handle, dup), 0);
        user_close(std::ptr::null(), dup);
        assert!(!valid(dup));

        user_close(std::ptr::null(), handle);
        assert!(!valid(handle));
        // Closing again is a no-op.
        user_close(std::ptr::null(), handle);
    }

    #[test]
    fn gamertag_used_size_is_optional() {
        // The title's provider fill (`+0x3db1225`) asks for the classic tag
        // into a 21-byte buffer and passes no `gamertagUsed`; the GDK marks it
        // `_Out_opt_`.
        let handle = new_handle();
        let expected = gamertag();
        let mut tag = [0x5a_u8; 0x15];
        assert_eq!(
            user_get_gamertag(
                std::ptr::null(),
                handle,
                0,
                tag.len(),
                tag.as_mut_ptr().cast::<c_char>(),
                std::ptr::null_mut()
            ),
            S_OK
        );
        assert_eq!(&tag[..expected.len()], expected);
        assert_eq!(tag[expected.len()], 0);
    }

    #[test]
    fn gamertag_tag_components_return_the_tag() {
        let handle = new_handle();
        let expected = gamertag();
        for component in [0, 1, 3] {
            let mut tag = [0x5a_u8; 16];
            let mut used = 0usize;
            assert_eq!(
                user_get_gamertag(
                    std::ptr::null(),
                    handle,
                    component,
                    tag.len(),
                    tag.as_mut_ptr().cast::<c_char>(),
                    &mut used
                ),
                S_OK
            );
            assert_eq!(used, expected.len() + 1);
            assert_eq!(&tag[..expected.len()], expected);
            assert_eq!(tag[expected.len()], 0);
            if std::env::var_os("RIPTIDE_GAMERTAG").is_none() {
                assert_eq!(&tag[..b"Player\0".len()], b"Player\0");
            }
        }
        user_close(std::ptr::null(), handle);
    }

    #[test]
    fn gamertag_component_two_returns_only_a_nul_suffix() {
        let handle = new_handle();
        let mut tag = [0x5a_u8; 16];
        let mut used = usize::MAX;
        assert_eq!(
            user_get_gamertag(
                std::ptr::null(),
                handle,
                2,
                tag.len(),
                tag.as_mut_ptr().cast::<c_char>(),
                &mut used
            ),
            S_OK
        );
        assert_eq!(used, 1);
        assert_eq!(tag[0], 0);
        user_close(std::ptr::null(), handle);
    }

    #[test]
    fn gamertag_component_two_keeps_the_size_contract() {
        let handle = new_handle();
        let mut tag = [0x5a_u8; 16];
        let mut used = usize::MAX;
        assert_eq!(
            user_get_gamertag(
                std::ptr::null(),
                handle,
                2,
                0,
                tag.as_mut_ptr().cast::<c_char>(),
                &mut used
            ),
            E_INSUFFICIENT_BUFFER
        );
        assert_eq!(used, 1);
        assert_eq!(tag, [0x5a_u8; 16]);

        let mut used = usize::MAX;
        assert_eq!(
            user_get_gamertag(
                std::ptr::null(),
                handle,
                2,
                0,
                std::ptr::null_mut(),
                &mut used
            ),
            S_OK
        );
        assert_eq!(used, 1);
        user_close(std::ptr::null(), handle);
    }

    #[test]
    fn the_user_object_answers_the_device_association_interface() {
        let mut out: *mut core::ffi::c_void = std::ptr::null_mut();
        let iid = DEVICE_IID;
        assert_eq!(query_interface(&OBJECT, &iid, &mut out), S_OK);
        assert_eq!(out as *const Object, &DEVICE_OBJECT as *const Object);
    }

    #[test]
    fn find_for_device_hands_out_the_signed_in_user() {
        let mut out: *mut core::ffi::c_void = std::ptr::null_mut();
        assert_eq!(find_for_device_for(true, 0x1234, &mut out), S_OK);
        assert!(valid(out), "the associated handle must be a live user");
        let mut none: *mut core::ffi::c_void = std::ptr::null_mut();
        assert_eq!(
            find_for_device_for(false, 0x1234, &mut none),
            USER_NOT_FOUND
        );
        assert!(none.is_null(), "the refusing path writes no handle");
    }

    #[test]
    fn change_registration_succeeds() {
        let mut token = 0u64;
        let callback = std::ptr::dangling::<core::ffi::c_void>();
        assert_eq!(
            user_register_change(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                callback,
                &mut token
            ),
            S_OK
        );
        assert_eq!(token, 1);
        assert_eq!(user_unregister_change(std::ptr::null(), token, 0), 1);
    }

    #[test]
    fn resolve_privilege_async_completes_and_its_result_takes_it() {
        type Begin = extern "system" fn(
            *const Object,
            *mut core::ffi::c_void,
            u32,
            u32,
            *mut AsyncBlock,
        ) -> HResult;
        type Result = extern "system" fn(*const Object, *mut AsyncBlock) -> HResult;
        let begin: Begin = crate::hle::xgameruntime::method(&OBJECT, 21 * 8);
        let result: Result = crate::hle::xgameruntime::method(&OBJECT, 22 * 8);
        let handle = new_handle();
        // SAFETY: an all-zero block is what the title passes for a new call.
        let mut block: AsyncBlock = unsafe { std::mem::zeroed() };

        assert_eq!(begin(&OBJECT, handle, 0, 0, &mut block), S_OK);
        assert_eq!(
            crate::hle::xasync::XAsyncGetStatus(&mut block, false),
            S_OK,
            "the call is already over before the title waits"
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
        assert_eq!(size, 0, "the grant carries no result data");
        assert_eq!(result(&OBJECT, &mut block), S_OK);

        assert_eq!(
            begin(&OBJECT, handle, 0, 0, std::ptr::null_mut()),
            E_INVALIDARG
        );
        assert_eq!(
            begin(&OBJECT, std::ptr::null_mut(), 0, 0, &mut block),
            E_INVALIDARG
        );
        let closed = new_handle();
        user_close(std::ptr::null(), closed);
        assert_eq!(begin(&OBJECT, closed, 0, 0, &mut block), E_INVALIDARG);
        assert_eq!(result(&OBJECT, std::ptr::null_mut()), E_INVALIDARG);
        user_close(std::ptr::null(), handle);
    }

    #[test]
    fn the_token_slots_are_the_logging_stubs_and_the_rest_stay_fail() {
        assert_eq!(VTABLE.0[23], token_and_signature as *const ());
        assert_eq!(VTABLE.0[26], token_and_signature_utf16 as *const ());
        for slot in [24usize, 25, 27, 28, 29, 30, 31, 32] {
            assert_eq!(VTABLE.0[slot], fail as *const (), "slot {slot}");
        }
        assert_eq!(VTABLE.0[39], msa_token as *const ());
        assert_eq!(VTABLE.0[47], signout_present as *const ());
        assert_eq!(VTABLE.0[48], missing::<48> as *const ());
        assert_eq!(VTABLE.0[49], missing::<49> as *const ());
    }
}
