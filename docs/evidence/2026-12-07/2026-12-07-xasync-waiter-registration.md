command: cargo test --locked -p riptide-loader hle::xasync
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: XTaskQueue slots 0xa0/0xa8 keep the title's event per (queue, port) registration, signal it when a task reaches that port, stop after unregister, return E_INVALIDARG for a null token or handle, and never invoke the accepted callback; the red-first tests fail against the old E_NOTIMPL slots and all 26 xasync tests pass after the wiring
title: Register xasync waiters on a task-queue port (#1250, claim #1399)

# Register xasync waiters on a task-queue port (#1250, claim #1399)

Slots 0xa0 and 0xa8 were bound to `missing::<20>` and `missing::<21>`, so
`XTaskQueueRegisterWaiter` returned `E_NOTIMPL` and wrote no token, and
`XTaskQueueUnregisterWaiter` did nothing. The handlers now keep the title's
event for each registration (token, port and handle) on its queue, signal every
event registered for a port when a task reaches that port, and drop the
registration on unregister. The callback and context arguments are accepted
but never stored or invoked.

The implementation is at
`crates/riptide-loader/src/hle/xasync.rs:210-214` (the `Waiter` record),
`crates/riptide-loader/src/hle/xasync.rs:283-301` (`Queue::deliver`, which
signals a queued port after it takes the task and an immediate port before its
inline callback runs), `crates/riptide-loader/src/hle/xasync.rs:304-328`
(`signal_waiters`), `crates/riptide-loader/src/hle/xasync.rs:549-572`
(register) and `crates/riptide-loader/src/hle/xasync.rs:576-580` (unregister).
The vtable binds them at `crates/riptide-loader/src/hle/xasync.rs:1286-1287`.
A failed `SetEvent` captures `GetLastError` immediately, then logs the handle,
token, port and error under `RIPTIDE_QUEUE_TRACE` after releasing the waiter
lock. The register doc states that the title's handle must stay open until it
is unregistered; the runtime never closes it.

## Header parameter order

No GDK header is vendored in this repository. The order was confirmed against
two Microsoft sources on 2026-12-07:

- Microsoft Learn, `XTaskQueueRegisterWaiter` (`view=gdk-2610`):
  `XTaskQueueHandle queue, XTaskQueuePort port, HANDLE waitHandle, void*
  callbackContext, XTaskQueueCallback* callback, XTaskQueueRegistrationToken*
  token`; `XTaskQueueUnregisterWaiter` takes `XTaskQueueHandle queue,
  XTaskQueueRegistrationToken token`.
  <https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/system/xtaskqueue/functions/xtaskqueueregisterwaiter?view=gdk-2610>
  and
  <https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/system/xtaskqueue/functions/xtaskqueueunregisterwaiter?view=gdk-2610>.
- Microsoft's own `Include/XTaskQueue.h` in `microsoft/libHttpClient` at
  commit `a91d4592d0c8708ffc73fa08f4eb25601971dbe9` declares the same order at
  lines 264-271 and the unregister at lines 278-281; lines 78-81 define
  `XTaskQueueRegistrationToken` as `struct { uint64_t token; }`.
  <https://github.com/microsoft/libHttpClient/blob/a91d4592d0c8708ffc73fa08f4eb25601971dbe9/Include/XTaskQueue.h>.

The Rust signature follows that order. The token stays the existing `u64`
representation used by the monitor slots: a pointer to `u64` on register and
`u64` by value on unregister. This change does not introduce a new token type
or alter any other slot.

The header describes the queue as monitoring the handle and invoking the
callback once the handle is satisfied. This slice implements the narrower
contract in issue #1250 instead: the caller's event is signaled when a task is
submitted to the registered port, and the callback is accepted but never
invoked. Unregister removes the registration; it does not close the title's
handle.

## Red first

Three tests were added before the handlers:

- `a_waiter_signals_on_a_submission_until_it_is_unregistered`
- `waiter_registration_without_a_token_is_invalid`
- `waiter_registration_without_an_event_is_invalid`

They call slots 0xa0 and 0xa8, which existed as `missing`, so the unchanged
module compiled and the failure was behavioural rather than a missing name:

```text
$ cargo test --locked -p riptide-loader hle::xasync
test hle::xasync::tests::a_waiter_signals_on_a_submission_until_it_is_unregistered ... FAILED
test hle::xasync::tests::waiter_registration_without_a_token_is_invalid ... FAILED
test hle::xasync::tests::waiter_registration_without_an_event_is_invalid ... FAILED

---- hle::xasync::tests::a_waiter_signals_on_a_submission_until_it_is_unregistered stdout ----
thread 'hle::xasync::tests::a_waiter_signals_on_a_submission_until_it_is_unregistered' panicked at crates\riptide-loader\src\hle\xasync.rs:2217:9:
assertion `left == right` failed
  left: -2147467263
 right: 0

---- hle::xasync::tests::waiter_registration_without_a_token_is_invalid stdout ----
thread 'hle::xasync::tests::waiter_registration_without_a_token_is_invalid' panicked at crates\riptide-loader\src\hle\xasync.rs:2266:9:
assertion `left == right` failed
  left: -2147467263
 right: -2147024809

---- hle::xasync::tests::waiter_registration_without_an_event_is_invalid stdout ----
thread 'hle::xasync::tests::waiter_registration_without_an_event_is_invalid' panicked at crates\riptide-loader\src\hle\xasync.rs:2298:9:
assertion `left == right` failed
  left: -2147467263
 right: -2147024809

test result: FAILED. 19 passed; 3 failed; 0 ignored; 0 measured; 403 filtered out; finished in 0.22s
```

`-2147467263` is `0x80004001`, `E_NOTIMPL`; `-2147024809` is `0x80070057`,
`E_INVALIDARG`.

## Passing run

The main test creates a manual queue and a manual-reset event with
`CreateEventW`, registers the event on the work port with a callback, and
submits a work callback. `WaitForSingleObject(event, 0)` returns
`WAIT_OBJECT_0`, and the callback counter stays zero. It then resets the event,
unregisters with the returned token, submits again, and
`WaitForSingleObject(event, 0)` returns `WAIT_TIMEOUT`. The null-token test
gets `E_INVALIDARG`, then submits and proves the failed registration did not
signal the event. The null-handle test gets `E_INVALIDARG` and leaves the
token at zero.

Two review follow-ups pin the contract more tightly.
`waiters_signal_only_their_own_port_and_token` registers two events on the
work port and one on the completion port, proves a work submission signals
both work events and not the completion event, unregisters one work token and
proves only the other work event is still signaled, then proves a completion
submission signals only the completion event.
`waiter_registration_on_an_unknown_port_is_invalid` passes port 2 and gets
`E_INVALIDARG`. These two passed on the existing per-port/token
implementation; they are regression coverage, not a new production change.
`waiters_signal_on_thread_pool_and_serialized_ports` submits on a ThreadPool
and a SerializedThreadPool work port and waits up to 5 s for each event; it
also pins the queued modes the manual test does not reach.

The immediate-port test was red before its fix. An immediate port runs the
callback inside `submit`, and the first version signaled after `submit`
returned, so the callback observed an unsignaled event:

```text
$ cargo test --locked -p riptide-loader hle::xasync::tests::an_immediate_port_signals_before_its_callback_runs -- --nocapture
thread 'hle::xasync::tests::an_immediate_port_signals_before_its_callback_runs' panicked at crates\riptide-loader\src\hle\xasync.rs:2364:9:
the event was not set before the callback ran
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 425 filtered out; finished in 0.00s
```

`Queue::deliver` now signals an immediate port before calling `submit`, while
a queued port is still signaled after the task is enqueued. With that fix the
test passes:

```text
$ cargo test --locked -p riptide-loader hle::xasync
running 26 tests
test hle::xasync::tests::a_waiter_signals_on_a_submission_until_it_is_unregistered ... ok
test hle::xasync::tests::an_immediate_port_signals_before_its_callback_runs ... ok
test hle::xasync::tests::waiters_signal_on_thread_pool_and_serialized_ports ... ok
test hle::xasync::tests::waiters_signal_only_their_own_port_and_token ... ok
test hle::xasync::tests::waiter_registration_on_an_unknown_port_is_invalid ... ok
test hle::xasync::tests::waiter_registration_without_a_token_is_invalid ... ok
test hle::xasync::tests::waiter_registration_without_an_event_is_invalid ... ok
test hle::xasync::tests::every_provider_method_has_a_signature_claim ... ok
test hle::xasync::tests::manual_ports_run_callbacks_when_dispatched ... ok
test hle::xasync::tests::async_calls_complete_and_return_results ... ok
test hle::xasync::tests::a_new_block_where_a_result_was_left_begins_a_call ... ok
test hle::xasync::tests::a_finished_calls_work_result_leaves_the_next_call_alone ... ok
test hle::xasync::tests::a_canceled_call_leaves_the_next_call_alone ... ok
test hle::xasync::tests::a_nonnegative_completion_still_returns_its_payload ... ok
test hle::xasync::tests::canceling_a_completed_call_leaves_it_alone ... ok
test hle::xasync::tests::a_second_complete_keeps_the_first_result_and_one_callback ... ok
test hle::xasync::tests::cancel_after_complete_adds_no_completion ... ok
test hle::xasync::tests::complete_after_cancel_does_not_revive_the_call ... ok
test hle::xasync::tests::null_parameters_are_rejected_without_touching_the_call ... ok
test hle::xasync::tests::a_released_block_is_not_dispatchable ... ok
test hle::xasync::tests::status_waits_for_cleanup_to_publish_the_result ... ok
test hle::xasync::tests::run_returns_the_work_result ... ok
test hle::xasync::tests::pool_callbacks_may_wait_for_each_other ... ok
test hle::xasync::tests::terminate_ends_a_waiting_dispatch ... ok
test hle::xasync::tests::terminate_cancels_what_is_queued ... ok
test hle::xasync::tests::terminate_cancels_delayed_callbacks ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 403 filtered out; finished in 0.22s
```

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 430 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.56s

$ python tools/citation-check.py
citation-check: checked 447 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 447 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

$ git diff --check HEAD^..HEAD
(exit 0)
```

These counts are at the merged head after `upstream/master` `e79d34f`; that
merge is the one xgamesave test that took the loader suite from 429 to 430.

## Scope

Changed:

- `crates/riptide-loader/src/hle/xasync.rs` (slots 0xa0 and 0xa8, the waiter
  record, the signal on delivery, the register/unregister handlers and their
  tests; no other slot or the loader ABI changed)
- `docs/evidence/2026-12-07/2026-12-07-xasync-waiter-registration.md` (this
  file)
- `docs/evidence/INDEX.md` (regenerated)

The callback and context arguments are accepted and unused, as issue #1250
specifies. No game data and no GPU workload were used. The tests use a
synthetic manual queue and a plain Win32 event.

`METHOD_NAMES` and the `bind.rs` signature-claim table were left unchanged
because the claim table is outside the issue's declared file scope. Slots
0xa0/0xa8 are therefore not yet covered by
`every_provider_method_has_a_signature_claim`; a follow-up should add both
names and claims (register arity 6, unregister arity 2).
