command: bash tools/dxil-validate.tests.sh
date: 2026-12-04
host: WSL/Linux; bash 5; Python 3.14.7; no DXC; no network; no Wine
result: Missing archive is a named SKIP, a synthetic archive reaches the validator success path via a test-only checksum override, and a wrong checksum still exits 2; curl is never called.
title: Network-free DXIL validator gate (#671)

# Network-free DXIL validator gate (#671)

`tools/dxil-validate.tests.sh` no longer depends on a real DXC archive:

- Missing archive: the validator still names `DXC archive not found`; the gate
  reports `SKIP dxil-validate: DXC archive not found (no network fetch attempted)`
  and exits 0.
- Synthetic archive: the test writes a temp zip with the three expected entries,
  sets `RIPTIDE_DXC_SHA256` to its hash, and shadows `wine`/`winepath`. The validator
  reaches its success path and the test reports PASS.
- Wrong checksum: still `DXC archive SHA-256 mismatch` with exit 2 before extraction.
- `curl` is shadowed by a recorder that fails if called; all three cases assert it was
  never invoked.

`RIPTIDE_DXC_SHA256` is the test-only checksum override in `dxil-validate.sh`; the
production default remains the pinned `c3a3a2ae...f113`.

```text
$ bash tools/dxil-validate.tests.sh
dxil-validate: DXC archive not found: .../cache/dxc_2026_11_26.zip (use --fetch to download it)
SKIP dxil-validate: DXC archive not found (no network fetch attempted)
DXIL validator: synthetic PASS
PASS dxil-validate: synthetic archive reached the validator success path.
dxil-validate: DXC archive SHA-256 mismatch: dxc_2026_11_26.zip
DXIL validator archive gate passed.
exit=0
```
