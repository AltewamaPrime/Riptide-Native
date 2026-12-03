//! `chad.dll`: the console's audio DSP — streams that convolve blocks of float
//! samples with an impulse response.
//!
//! Reference: `victory-hle/src/modules/dsp.rs:1-268` (public-v082). The title
//! connects once with a memory block, activates streams, and submits one
//! command per block; the status block's `completed`/`result` words and the
//! ticket round-trip. This port makes the DSP control path real (`Dsp`,
//! `Stream`, `Status` objects, activate/submit/deactivate) and leaves the
//! convolution/playback uncomputed: the output block is silence and the log
//! names it. There is no fake S_OK without the real status update.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::Mutex;

use super::HleExport;
use super::HleModule;
use super::xasync::E_INVALIDARG;
use super::xgameruntime::{HRESULT, S_OK};

const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;

const CONVOLUTION: u32 = 1;
/// Option bits that need a stereo stream, and one convolution refuses.
const STEREO_OPTIONS: u32 = 2 | 8;
const NOT_FOR_CONVOLUTION: u32 = 4;

pub struct Dsp {
    max_streams: u32,
    active: Mutex<u32>,
}

/// What activation describes (reference `dsp.rs:63-71`).
#[repr(C, packed)]
pub struct StreamDesc {
    kind: u32,
    options: u32,
    frames: u32,
    channels: u32,
    ir_floats: u32,
    ir: *const f32,
}

/// The status block a stream's owner polls.
#[repr(C)]
pub struct Status {
    submitted: u32,
    completed: u32,
    reserved: u32,
    result: HRESULT,
}

pub struct Stream {
    dsp: *mut Dsp,
    kind: u32,
    options: u32,
    frames: u32,
    channels: u32,
    status: Box<Status>,
}

/// One block of work (reference `dsp.rs:92-98`).
#[repr(C)]
pub struct Command {
    gains: [f32; 2],
    input: *const f32,
    output: *mut f32,
    reserved: u64,
}

fn valid(desc: &StreamDesc) -> bool {
    let (kind, options, frames, channels) = (desc.kind, desc.options, desc.frames, desc.channels);
    let shape = if kind == CONVOLUTION {
        (1..=2).contains(&channels)
            && matches!(frames, 0x200 | 0x400)
            && options & NOT_FOR_CONVOLUTION == 0
    } else {
        channels == 1 && matches!(frames, 0x200 | 0x400 | 0x800)
    };
    shape && (options & STEREO_OPTIONS == 0 || channels == 2)
}

pub extern "system" fn XDspConnectWithMaximumStreamLimit(
    base: *mut c_void,
    base_length: u32,
    ir_seconds: u32,
    max_streams: u32,
    max_channels: u32,
    out: *mut *mut Dsp,
) -> HRESULT {
    if base.is_null()
        || !(0x1_0000..=0x1F40_0000).contains(&base_length)
        || ir_seconds > 0x80
        || max_streams > 0x100
        || max_channels > 2
    {
        return E_INVALIDARG;
    }
    if out.is_null() {
        return E_POINTER;
    }
    eprintln!(
        "D12-DSP connect base={base:p} length={base_length} ir_seconds={ir_seconds} max_streams={max_streams} max_channels={max_channels}"
    );
    let dsp = Box::new(Dsp {
        max_streams,
        active: Mutex::new(0),
    });
    // SAFETY: checked non-null.
    unsafe { out.write(Box::into_raw(dsp)) };
    S_OK
}

pub extern "system" fn XDspDisconnect(dsp: *mut Dsp) -> HRESULT {
    if dsp.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspConnectWithMaximumStreamLimit`; disconnected once,
    // after its streams.
    drop(unsafe { Box::from_raw(dsp) });
    S_OK
}

pub extern "system" fn XDspActivate(
    dsp: *mut Dsp,
    desc: *const StreamDesc,
    status: *mut *const Status,
    stream: *mut *mut Stream,
) -> HRESULT {
    if status.is_null() || stream.is_null() {
        return E_POINTER;
    }
    if dsp.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the title passes its description.
    let desc = unsafe { &*desc };
    if !valid(desc) {
        return E_INVALIDARG;
    }
    let (kind, options, frames, channels) = (desc.kind, desc.options, desc.frames, desc.channels);
    let (ir_floats, ir) = (desc.ir_floats, desc.ir);
    {
        // SAFETY: a connection from `XDspConnectWithMaximumStreamLimit`.
        let dsp_ref = unsafe { &*dsp };
        let mut active = dsp_ref
            .active
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if *active >= dsp_ref.max_streams {
            return E_OUTOFMEMORY;
        }
        *active += 1;
    }
    let new = Box::new(Stream {
        dsp,
        kind,
        options,
        frames,
        channels,
        status: Box::new(Status {
            submitted: 0,
            completed: 0,
            reserved: 0,
            result: S_OK,
        }),
    });
    // SAFETY: checked non-null.
    unsafe {
        status.write(&*new.status);
        stream.write(Box::into_raw(new));
    }
    eprintln!(
        "D12-DSP activate kind={kind} options={options} frames={frames} channels={channels} ir_floats={ir_floats} ir={ir:p} (convolution is not computed; playback is a separate slice)"
    );
    S_OK
}

pub extern "system" fn XDspDeactivate(stream: *mut Stream) -> HRESULT {
    if stream.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspActivate`; deactivated once.
    let stream = unsafe { Box::from_raw(stream) };
    // SAFETY: the connection outlives its streams.
    let dsp = unsafe { &*stream.dsp };
    *dsp.active.lock().unwrap_or_else(|error| error.into_inner()) -= 1;
    S_OK
}

/// Completes the command at once: the status/ticket are real, the output block
/// is silence. Convolution/playback is not computed here.
pub extern "system" fn XDspSubmitCommand(
    stream: *mut Stream,
    command: *const Command,
    ticket: *mut u32,
) -> HRESULT {
    if stream.is_null() || command.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: a stream from `XDspActivate`, the title's command.
    let (stream, command) = unsafe { (&mut *stream, &*command) };
    let samples = (stream.frames * stream.channels) as usize;
    if !command.output.is_null() {
        // Convolution/playback is not computed: the block is silence.
        // SAFETY: the title's output buffer holds one block of the stream.
        unsafe { std::ptr::write_bytes(command.output, 0, samples) };
    }
    let status = &mut *stream.status;
    let next = status.submitted.wrapping_add(1);
    // SAFETY: the status block is read by title code on other threads.
    unsafe {
        std::ptr::write_volatile(&mut status.submitted, next);
        std::ptr::write_volatile(&mut status.result, S_OK);
        std::ptr::write_volatile(&mut status.completed, next);
    }
    if !ticket.is_null() {
        // SAFETY: optional out parameter.
        unsafe { ticket.write(next) };
    }
    eprintln!(
        "D12-DSP submit kind={} options={} frames={} channels={} gains={:?} input={:p} reserved={} ticket={next} (convolution not computed; playback is a separate slice)",
        stream.kind,
        stream.options,
        stream.frames,
        stream.channels,
        command.gains,
        command.input,
        command.reserved
    );
    S_OK
}

pub fn module() -> HleModule {
    HleModule {
        dlls: &["chad.dll"],
        exports: vec![
            HleExport {
                name: "XDspConnectWithMaximumStreamLimit",
                address: XDspConnectWithMaximumStreamLimit as *const () as usize,
            },
            HleExport {
                name: "XDspDisconnect",
                address: XDspDisconnect as *const () as usize,
            },
            HleExport {
                name: "XDspActivate",
                address: XDspActivate as *const () as usize,
            },
            HleExport {
                name: "XDspDeactivate",
                address: XDspDeactivate as *const () as usize,
            },
            HleExport {
                name: "XDspSubmitCommand",
                address: XDspSubmitCommand as *const () as usize,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connect() -> (*mut Dsp, Vec<u8>) {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                0x10_0000,
                24,
                0x80,
                1,
                &mut dsp,
            ),
            S_OK
        );
        (dsp, base)
    }

    fn desc(kind: u32, options: u32, frames: u32, channels: u32) -> StreamDesc {
        StreamDesc {
            kind,
            options,
            frames,
            channels,
            ir_floats: 0,
            ir: std::ptr::null(),
        }
    }

    #[test]
    fn dsp_connect_activate_submit_round_trips() {
        let (dsp, _base) = connect();
        assert!(!dsp.is_null());
        let desc = desc(CONVOLUTION, 0, 0x400, 1);
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        assert!(!status.is_null());
        assert!(!stream.is_null());
        // SAFETY: a live stream made above.
        assert_eq!(unsafe { (*stream).dsp }, dsp);
        let input = vec![0.5f32; 0x400];
        let mut output = vec![1f32; 0x400];
        let command = Command {
            gains: [1.0, 1.0],
            input: input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        let mut ticket = 0;
        assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
        assert_ne!(ticket, 0);
        assert!(output.iter().all(|&sample| sample == 0.0));
        // SAFETY: the status block is the stream's.
        let (completed, result) = unsafe { ((*status).completed, (*status).result) };
        assert_eq!((completed, result), (ticket, S_OK));
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    #[test]
    fn dsp_rejects_bad_arguments() {
        let mut dsp = std::ptr::null_mut();
        let mut base = vec![0u8; 0x10_0000];
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(std::ptr::null_mut(), 0x10_0000, 24, 1, 1, &mut dsp,),
            E_INVALIDARG
        );
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(base.as_mut_ptr().cast(), 0x1000, 24, 1, 1, &mut dsp,),
            E_INVALIDARG
        );
        assert_eq!(XDspDisconnect(std::ptr::null_mut()), E_INVALIDARG);
        let (dsp, _base) = connect();
        let bad = desc(CONVOLUTION, 2, 0x400, 1);
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(
            XDspActivate(dsp, &bad, &mut status, &mut stream),
            E_INVALIDARG
        );
        assert_eq!(XDspDeactivate(std::ptr::null_mut()), E_INVALIDARG);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }
}
