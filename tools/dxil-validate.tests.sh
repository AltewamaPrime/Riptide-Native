#!/usr/bin/env bash
# Exercise the archive gate without networking, Wine, or a real DXC archive.
#
# The missing-archive case is a named skip: CI has no archive and must not fetch
# one. The synthetic case builds a temp archive, points the checksum at it and
# shadows wine/winepath, so the validator reaches its success line without ever
# calling curl.
set -euo pipefail

validator=$(dirname -- "${BASH_SOURCE[0]}")/dxil-validate.sh
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
export RIPTIDE_DXC_DIR="$stage/cache" UNEXPECTED_CALL="$stage/unexpected"
mkdir -p -- "$stage/bin" "$RIPTIDE_DXC_DIR"

# Any network attempt is a hard failure, even if the host has curl.
printf '#!/bin/sh\nprintf "%%s\\n" "$0" >>"$UNEXPECTED_CALL"\nexit 99\n' >"$stage/bin/curl"
chmod +x "$stage/bin/curl"
printf '#!/bin/sh\nprintf "%%s\\n" "$1"\n' >"$stage/bin/winepath"
printf '#!/bin/sh\nprintf "DXIL validator: synthetic PASS\\n"\n' >"$stage/bin/wine"
chmod +x "$stage/bin/winepath" "$stage/bin/wine"
export PATH="$stage/bin:$PATH"

blob="$stage/control input.bc"
printf 'placeholder input\n' >"$blob"

assert_no_network() {
    if [[ -e $UNEXPECTED_CALL ]]; then
        cat -- "$UNEXPECTED_CALL" >&2
        exit 1
    fi
}

# 1. Missing archive: named skip, not a failed gate.
code=0
bash "$validator" "$blob" >"$stage/output" 2>&1 || code=$?
if [[ $code != 2 ]] || ! grep -F -- 'DXC archive not found:' "$stage/output"; then
    cat -- "$stage/output"
    printf 'Expected the named missing-archive skip (exit 2), got %s\n' "$code" >&2
    exit 1
fi
assert_no_network
printf 'SKIP dxil-validate: DXC archive not found (no network fetch attempted)\n'

# 2. Synthetic archive: checksum override points at the temp zip; the fake wine
#    reports the validator's success path.
python3 - "$RIPTIDE_DXC_DIR/dxc_2026_11_26.zip" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as archive:
    for name in ("bin\\x64\\dxv.exe", "bin\\x64\\dxil.dll", "bin\\x64\\dxcompiler.dll"):
        archive.writestr(name, b"synthetic")
PY
sum=$(sha256sum <"$RIPTIDE_DXC_DIR/dxc_2026_11_26.zip")
export RIPTIDE_DXC_SHA256=${sum%% *}
code=0
bash "$validator" "$blob" >"$stage/output" 2>&1 || code=$?
if [[ $code != 0 ]] || ! grep -F -- 'synthetic PASS' "$stage/output"; then
    cat -- "$stage/output"
    printf 'Expected the synthetic archive to pass, got exit %s\n' "$code" >&2
    exit 1
fi
assert_no_network
printf 'PASS dxil-validate: synthetic archive reached the validator success path.\n'

# 3. A wrong checksum still fails before extraction or Wine.
printf 'not a DXC archive\n' >"$RIPTIDE_DXC_DIR/dxc_2026_11_26.zip"
export RIPTIDE_DXC_SHA256=0000000000000000000000000000000000000000000000000000000000000000
code=0
bash "$validator" "$blob" >"$stage/output" 2>&1 || code=$?
if [[ $code != 2 ]] || ! grep -F -- 'DXC archive SHA-256 mismatch:' "$stage/output"; then
    cat -- "$stage/output"
    printf 'Expected a checksum refusal (exit 2), got %s\n' "$code" >&2
    exit 1
fi
assert_no_network

printf 'DXIL validator archive gate passed.\n'
