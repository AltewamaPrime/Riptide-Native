//! `xapu.dll`: the console's audio decoder connection.
//!
//! Reference: `victory-hle/src/modules/apu.rs:1-402` (public-v082). The title
//! connects during audio init, activates a stream, and polls the result queue.
//! This implements the real connection, the command/result bookkeeping and the
//! activate/reset/deactivate control results. `PROCESS` (Opus/XMA decode) is a
//! named `E_NOTIMPL`: the menu frame needs no audio output, and playback is a
//! separate slice.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::alloc::Layout;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};

use super::HleExport;
use super::HleModule;
use super::xasync::E_INVALIDARG;
use super::xgameruntime::{HRESULT, S_OK};

const E_NOTIMPL: HRESULT = 0x8000_4001_u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;
const QUEUE_FULL: HRESULT = 0x8AC8_1000_u32 as i32;
const PENDING_RESULTS: HRESULT = 0x8AC8_1001_u32 as i32;
const INVALID_COMMAND: HRESULT = 0x8AC8_1002_u32 as i32;
const INVALID_STREAM: HRESULT = 0x8AC8_1003_u32 as i32;
const ALREADY_ACTIVE: HRESULT = 0x8AC8_1005_u32 as i32;

const ACTIVATE: u32 = 1;
const DEACTIVATE: u32 = 2;
const PROCESS: u32 = 3;
const NOTIFY: u32 = 4;
const RESET: u32 = 5;

/// Command option: signal the connection's event when the result is ready.
const SIGNAL: u32 = 1;
const RESULT_EVENT: u32 = 8;

#[repr(C)]
pub struct ConnectInput {
    process: u32,
    streams: u32,
    commands_per_stream: u32,
    memory: u32,
    frames_per_output: u32,
    options: u32,
}

#[repr(C)]
pub struct ConnectOutput {
    memory: *mut c_void,
    result_event: HANDLE,
}

/// What every command starts with, and what its result echoes.
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct CommandId {
    kind: u32,
    stream: u32,
    sequence: u32,
    options: u32,
    context: u64,
}

#[repr(C, packed)]
struct Activate {
    id: CommandId,
    channels: u32,
    init_length: u32,
    init: *const c_void,
    start_pitch: f32,
    processing_length: u32,
    processing: *mut c_void,
}

/// The result the title dequeues; 80 bytes, as the reference asserts.
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct ApuResult {
    id: CommandId,
    state: u32,
    state_data: u64,
    usec: u64,
    error: HRESULT,
    frames: u32,
    output_length: u32,
    output: *mut u8,
    pitch: f32,
    input_length: u32,
    input: *const u8,
}

const _: () = assert!(std::mem::size_of::<ApuResult>() == 0x50);

struct State {
    active: Vec<bool>,
    queued: Vec<u32>,
    results: VecDeque<ApuResult>,
    commands: u32,
    dequeued: u32,
}

/// The handle `XApuConnect` returns. The memory is the title's packet/output
/// block; decode state is deliberately absent until playback is implemented.
pub struct Connection {
    memory: *mut u8,
    layout: Layout,
    event: HANDLE,
    options: u32,
    per_stream: u32,
    streams: usize,
    state: Mutex<State>,
}

fn lock(connection: &Connection) -> std::sync::MutexGuard<'_, State> {
    connection
        .state
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

pub extern "system" fn XApuConnect(
    input: *const ConnectInput,
    output: *mut ConnectOutput,
    handle: *mut *mut Connection,
) -> HRESULT {
    if input.is_null() || output.is_null() || handle.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null.
    let input = unsafe { &*input };
    eprintln!(
        "D3D12-XAPU connect input process={} streams={} commands_per_stream={} memory={} frames_per_output={} options={:#x}",
        input.process,
        input.streams,
        input.commands_per_stream,
        input.memory,
        input.frames_per_output,
        input.options
    );
    if !(1..=500).contains(&input.streams)
        || !(1..=16).contains(&input.commands_per_stream)
        || input.memory == 0
    {
        return E_INVALIDARG;
    }
    if input.process != 1 {
        eprintln!(
            "D3D12-XAPU connect process={} not implemented; decode/playback stays a named failure",
            input.process
        );
        return E_NOTIMPL;
    }
    if input.frames_per_output != 0 {
        return E_INVALIDARG;
    }
    let Ok(layout) = Layout::from_size_align(input.memory as usize, 16) else {
        return E_INVALIDARG;
    };
    // SAFETY: non-zero size.
    let memory = unsafe { std::alloc::alloc_zeroed(layout) };
    if memory.is_null() {
        return E_OUTOFMEMORY;
    }
    let event = if input.options & RESULT_EVENT != 0 {
        // SAFETY: plain auto-reset event, no name.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        if event.is_null() {
            // SAFETY: allocated above with `layout`.
            unsafe { std::alloc::dealloc(memory, layout) };
            return E_OUTOFMEMORY;
        }
        event
    } else {
        std::ptr::null_mut()
    };
    let streams = input.streams as usize;
    let connection = Box::new(Connection {
        memory,
        layout,
        event,
        options: input.options,
        per_stream: input.commands_per_stream,
        streams,
        state: Mutex::new(State {
            active: vec![false; streams],
            queued: vec![0; streams],
            results: VecDeque::new(),
            commands: 0,
            dequeued: 0,
        }),
    });
    // SAFETY: checked non-null.
    unsafe {
        output.write(ConnectOutput {
            memory: memory.cast(),
            result_event: event,
        });
        handle.write(Box::into_raw(connection));
    }
    eprintln!(
        "D3D12-XAPU connect streams={} commands_per_stream={} memory={} options={:#x} (control results only; playback stays a named failure)",
        input.streams, input.commands_per_stream, input.memory, input.options
    );
    S_OK
}

pub extern "system" fn XApuEnqueueCommand(
    handle: *mut Connection,
    command: *const CommandId,
    total: *mut u32,
) -> HRESULT {
    if handle.is_null() || command.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: a connection from `XApuConnect`; every command starts with an id.
    let (connection, id) = unsafe { (&*handle, command.read_unaligned()) };
    let mut state = lock(connection);
    let stream = id.stream as usize;
    if stream >= state.active.len() {
        return INVALID_STREAM;
    }
    if state.queued[stream] >= connection.per_stream {
        return QUEUE_FULL;
    }
    let mut result = ApuResult {
        id,
        state: 0,
        state_data: 0,
        usec: 0,
        error: S_OK,
        frames: 0,
        output_length: 0,
        output: std::ptr::null_mut(),
        pitch: 1.0,
        input_length: 0,
        input: std::ptr::null(),
    };
    match id.kind {
        ACTIVATE => {
            // SAFETY: an activate command is this struct.
            let channels = unsafe { command.cast::<Activate>().read_unaligned() }.channels;
            result.error = if state.active[stream] {
                ALREADY_ACTIVE
            } else if (1..=2).contains(&channels) {
                state.active[stream] = true;
                S_OK
            } else {
                E_INVALIDARG
            };
            eprintln!(
                "D3D12-XAPU activate stream={stream} channels={channels} -> {:#010x} (no decoder)",
                result.error as u32
            );
        }
        DEACTIVATE => state.active[stream] = false,
        RESET | NOTIFY => {}
        PROCESS => {
            eprintln!(
                "D3D12-XAPU process stream={stream} (Opus/XMA decode not implemented; playback is a separate slice)"
            );
            return E_NOTIMPL;
        }
        _ => return INVALID_COMMAND,
    }
    state.queued[stream] += 1;
    state.commands = state.commands.wrapping_add(1);
    state.results.push_back(result);
    if !total.is_null() {
        // SAFETY: optional out parameter.
        unsafe { total.write(state.commands) };
    }
    if id.options & SIGNAL != 0 && !connection.event.is_null() {
        // SAFETY: our event.
        unsafe { SetEvent(connection.event) };
    }
    S_OK
}

pub extern "system" fn XApuDequeueResult(handle: *mut Connection, out: *mut ApuResult) -> HRESULT {
    if handle.is_null() || out.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: a connection from `XApuConnect`.
    let connection = unsafe { &*handle };
    let mut state = lock(connection);
    let Some(result) = state.results.pop_front() else {
        return PENDING_RESULTS;
    };
    let stream = result.id.stream as usize;
    state.queued[stream] -= 1;
    state.dequeued = state.dequeued.wrapping_add(1);
    // SAFETY: the title passes room for one result.
    unsafe { out.write_unaligned(result) };
    S_OK
}

pub extern "system" fn XApuGetResultCount(handle: *mut Connection, total: *mut u32) -> u32 {
    if handle.is_null() {
        return 0;
    }
    // SAFETY: a connection from `XApuConnect`.
    let connection = unsafe { &*handle };
    let state = lock(connection);
    if !total.is_null() {
        // SAFETY: optional out parameter.
        unsafe { total.write(state.dequeued) };
    }
    state.results.len() as u32
}

pub extern "system" fn XApuDisconnect(handle: *mut Connection) -> HRESULT {
    if handle.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XApuConnect`; disconnected once.
    let connection = unsafe { Box::from_raw(handle) };
    eprintln!(
        "D3D12-XAPU disconnect streams={} commands_per_stream={} options={:#x} (connection and memory freed; playback was not implemented)",
        connection.streams, connection.per_stream, connection.options
    );
    if !connection.event.is_null() {
        // SAFETY: our event.
        unsafe { CloseHandle(connection.event) };
    }
    // SAFETY: allocated by `XApuConnect` with this layout.
    unsafe { std::alloc::dealloc(connection.memory, connection.layout) };
    S_OK
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["xapu.dll"],
        exports: vec![
            HleExport {
                name: "XApuConnect",
                address: XApuConnect as *const () as usize,
            },
            HleExport {
                name: "XApuDisconnect",
                address: XApuDisconnect as *const () as usize,
            },
            HleExport {
                name: "XApuEnqueueCommand",
                address: XApuEnqueueCommand as *const () as usize,
            },
            HleExport {
                name: "XApuDequeueResult",
                address: XApuDequeueResult as *const () as usize,
            },
            HleExport {
                name: "XApuGetResultCount",
                address: XApuGetResultCount as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(process: u32, streams: u32, options: u32) -> ConnectInput {
        ConnectInput {
            process,
            streams,
            commands_per_stream: 4,
            memory: 0x1000,
            frames_per_output: 0,
            options,
        }
    }

    fn output() -> ConnectOutput {
        ConnectOutput {
            memory: std::ptr::null_mut(),
            result_event: std::ptr::null_mut(),
        }
    }

    fn id(kind: u32, stream: u32) -> CommandId {
        CommandId {
            kind,
            stream,
            sequence: 0,
            options: 0,
            context: 0,
        }
    }

    fn activate(stream: u32, channels: u32) -> Activate {
        Activate {
            id: id(ACTIVATE, stream),
            channels,
            init_length: 0,
            init: std::ptr::null(),
            start_pitch: 1.0,
            processing_length: 0,
            processing: std::ptr::null_mut(),
        }
    }

    #[test]
    fn xapu_connect_returns_a_real_connection_and_memory() {
        let input = input(1, 2, 0);
        let mut output = output();
        let mut handle: *mut Connection = std::ptr::null_mut();
        assert_eq!(XApuConnect(&input, &mut output, &mut handle), S_OK);
        assert!(!output.memory.is_null());
        assert!(!handle.is_null());
        // SAFETY: a live connection made above.
        assert_eq!(output.memory, unsafe { (*handle).memory.cast() });
        assert_eq!(XApuDisconnect(handle), S_OK);
    }

    #[test]
    fn xapu_connect_rejects_bad_input_and_non_decode() {
        let mut out = output();
        let mut handle: *mut Connection = std::ptr::null_mut();
        let bad_streams = input(1, 0, 0);
        assert_eq!(
            XApuConnect(&bad_streams, &mut out, &mut handle),
            E_INVALIDARG
        );
        let convert = input(2, 1, 0);
        assert_eq!(XApuConnect(&convert, &mut out, &mut handle), E_NOTIMPL);
        assert_eq!(XApuDisconnect(std::ptr::null_mut()), E_INVALIDARG);
    }

    #[test]
    fn xapu_connect_creates_the_result_event_when_asked() {
        let input = input(1, 1, RESULT_EVENT);
        let mut output = output();
        let mut handle: *mut Connection = std::ptr::null_mut();
        assert_eq!(XApuConnect(&input, &mut output, &mut handle), S_OK);
        assert!(!output.result_event.is_null());
        assert_eq!(XApuDisconnect(handle), S_OK);
    }

    #[test]
    fn an_activate_result_round_trips_and_process_is_a_named_failure() {
        let input = input(1, 2, 0);
        let mut output = output();
        let mut handle: *mut Connection = std::ptr::null_mut();
        assert_eq!(XApuConnect(&input, &mut output, &mut handle), S_OK);
        let activate = activate(0, 2);
        let mut total = 0u32;
        assert_eq!(
            XApuEnqueueCommand(handle, (&raw const activate).cast(), &mut total),
            S_OK
        );
        assert_eq!(total, 1);
        let mut count = 0u32;
        assert_eq!(XApuGetResultCount(handle, &mut count), 1);
        let mut result = ApuResult {
            id: id(0, 0),
            state: 0,
            state_data: 0,
            usec: 0,
            error: 0,
            frames: 0,
            output_length: 0,
            output: std::ptr::null_mut(),
            pitch: 0.0,
            input_length: 0,
            input: std::ptr::null(),
        };
        assert_eq!(XApuDequeueResult(handle, &mut result), S_OK);
        let (kind, error) = (result.id.kind, result.error);
        assert_eq!(kind, ACTIVATE);
        assert_eq!(error, S_OK);
        let process = id(PROCESS, 0);
        assert_eq!(
            XApuEnqueueCommand(handle, (&raw const process).cast(), &mut total),
            E_NOTIMPL
        );
        assert_eq!(XApuDequeueResult(handle, &mut result), PENDING_RESULTS);
        assert_eq!(XApuDisconnect(handle), S_OK);
    }
}
