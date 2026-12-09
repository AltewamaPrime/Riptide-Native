command: python tools/citation-check.py; python tools/citation-check.py --path docs/evidence/2026-12-07/2026-12-07-d3d12-stream-counters.md; python tools/anchor-check.py; python tools/payload-guard.py --diff-from upstream/master; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; git diff --check upstream/master...HEAD
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); NVIDIA GeForce RTX 5080; Python 3.14.5; no GPU workload and no title launch
result: the D3D12-STREAM row records lists, frames, draws, dispatches, copies, skipped_views and skipped_draws from the after-submit line, matching the emit and the run-124/run-16 evidence, and the citation, anchor, payload, evidence and whitespace gates pass
title: Document the D3D12-STREAM counters (#1254, claim #1428)

# Document the D3D12-STREAM counters (#1254, claim #1428)

The "What to record" table split one submitted `D3D12-STREAM` line into a
`Draws` row and a `Dispatches` row. A report could therefore record those two
counts and omit the line's `lists`, `frames`, `copies`, `skipped_views` and
`skipped_draws`. This change replaces the two rows with one `D3D12-STREAM` row
that names every count a run report must quote.

## Code

`log_stream_totals` reads the counters and prints them in one line
(`crates/riptide-loader/src/hle/d3d12_xs.rs:14688-14703`):

```text
D3D12-STREAM {context}: lists={lists} lists_per_frame={per_frame} frames={frames} calls={calls} draws={draws} skipped_views={views_skipped} skipped_draws={draws_skipped} dispatches={dispatches} copies={copies}
```

The successful submit path calls it as `log_stream_totals("after submit")`
(`crates/riptide-loader/src/hle/d3d12_xs.rs:10809`), after the queue submit and
the `D3D12-QUEUE submit` line. The close path calls the same function as
`log_stream_totals("after close")`
(`crates/riptide-loader/src/hle/d3d12_xs.rs:14909`).

## Evidence

The note at
`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1005`
quotes the counters for the four-pass composite loop. It does not include the
`D3D12-STREAM` prefix, and it elides `lists` and `calls`:

```text
loop (217 draws over 73 frames; `draws=217 skipped_draws=0 dispatches=28
skipped_views=4282 copies=0`)
```

The `lists` field appears on the close line of run 16 in
`docs/evidence/2026-12-02/2026-12-02-loader-live-16.md:22`:

```text
D3D12-STREAM after close: lists=581 ... calls=591 draws=0 dispatches=0 copies=0
```

| Field | Code | Run 124 note | Run 16 line |
| --- | --- | --- | --- |
| `lists` | `lists={lists}` | elided in the note | `lists=581` |
| `frames` | `frames={frames}` | `73 frames` | elided |
| `draws` | `draws={draws}` | `draws=217` | `draws=0` |
| `dispatches` | `dispatches={dispatches}` | `dispatches=28` | `dispatches=0` |
| `copies` | `copies={copies}` | `copies=0` | `copies=0` |
| `skipped_views` | `skipped_views={views_skipped}` | `skipped_views=4282` | elided |
| `skipped_draws` | `skipped_draws={draws_skipped}` | `skipped_draws=0` | elided |

The prefix table also moves its `D3D12-STREAM` citation from the unrelated
line it used before this change to the emitter at `d3d12_xs.rs:14703`. No field
was added that the line does not print.

## Old and new row

Old (`docs/live-runs.md` before this change):

```text
| Draws | the last `D3D12-STREAM after submit:` line, field `draws=` | `N`. |
| Dispatches | the same `D3D12-STREAM` line, field `dispatches=` | `N`. |
```

New:

```text
| `D3D12-STREAM` | the last `D3D12-STREAM after submit:` line | These seven required counters, each `N`: `lists=`, `frames=`, `draws=`, `dispatches=`, `copies=`, `skipped_views=` and `skipped_draws=`. |
```

## Gates

```text
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
citation-check (new entry): checked 5 citation(s) in 1 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 50 anchor link(s) in 479 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
payload-guard: checked 3 path(s); 0 problem(s)
evidence-index: docs/evidence/INDEX.md is up to date
evidence-check: checked 411 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale
git diff --check upstream/master...HEAD: exit 0
```

## Scope

Changed `docs/live-runs.md` (the `D3D12-STREAM` prefix row and the
`D3D12-STREAM` record row, not the gate table), this entry, and the generated
`docs/evidence/INDEX.md`. No code, counter, loader, gate-table, game-data or
other documentation change.
