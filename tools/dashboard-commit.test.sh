#!/usr/bin/env bash
# Exercise tools/dashboard-commit.sh against a temporary bare remote.
#
# Each case builds a throwaway bare remote and two clones, then shadows python3
# so the three generator calls are observable and write deterministic content.
# The bare remote's pre-receive hook rejects the first push (reject-once) or
# every push (reject-always). The conflict case advances the remote like a merge
# landing before the push, so the server rejects it as non-fast-forward and the
# rebase then conflicts. No network and no real remote is involved.
set -euo pipefail

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
under_test="$script_dir/dashboard-commit.sh"
stage=$(mktemp -d)
cleanup() {
    chmod -R u+w -- "$stage" 2>/dev/null || true
    rm -rf -- "$stage"
}
trap cleanup EXIT
failures=0

pass() { printf 'PASS: %s\n' "$*"; }
fail() { printf 'FAIL: %s\n' "$*" >&2; failures=$((failures + 1)); }

expect_zero() {
    local actual=$1 label=$2
    if [[ $actual -eq 0 ]]; then pass "$label"; else fail "$label (exit $actual)"; fi
}

expect_nonzero() {
    local actual=$1 label=$2
    if [[ $actual -ne 0 ]]; then pass "$label"; else fail "$label (unexpected exit 0)"; fi
}

expect_equal() {
    local actual=$1 expected=$2 label=$3
    if [[ $actual == "$expected" ]]; then
        pass "$label"
    else
        fail "$label (expected '$expected', got '$actual')"
    fi
}

expect_contains() {
    local text=$1 needle=$2 label=$3
    if [[ $text == *"$needle"* ]]; then
        pass "$label"
    else
        fail "$label (missing: $needle)"
    fi
}

fake_bin="$stage/bin"
mkdir -p -- "$fake_bin"
cat >"$fake_bin/python3" <<'PY'
#!/bin/sh
printf '%s\n' "$*" >>"$GEN_LOG"
count=$(wc -l <"$GEN_LOG" | tr -d ' ')
case "$*" in
    *tools/status-refresh.py*) printf 'generated-status %s\n' "$count" >docs/STATUS.md ;;
    *tools/dashboard.py*) printf 'generated-readme %s\n' "$count" >>README.md ;;
    *tools/progress.py*) printf 'generated-svg %s\n' "$count" >>docs/status.svg ;;
    *) printf 'fake python3: unexpected arguments: %s\n' "$*" >&2; exit 9 ;;
esac
PY
chmod +x -- "$fake_bin/python3"

new_case() {
    local name=$1 reject_limit=$2
    case_dir="$stage/$name"
    remote="$case_dir/remote.git"
    work="$case_dir/work"
    other="$case_dir/other"
    generator_log="$case_dir/generators.log"
    mkdir -p -- "$case_dir"

    git init -q --bare --initial-branch=master "$remote"
    local seed="$case_dir/seed"
    mkdir -p -- "$seed/docs"
    git -C "$seed" init -q --initial-branch=master
    git -C "$seed" config core.autocrlf false
    printf 'seed status\n' >"$seed/docs/STATUS.md"
    printf '# seed readme\n' >"$seed/README.md"
    printf '<svg>seed</svg>\n' >"$seed/docs/status.svg"
    git -C "$seed" add -- docs/STATUS.md README.md docs/status.svg
    git -C "$seed" -c user.name='Dashboard Test' \
        -c user.email='dashboard-test@example.invalid' \
        commit -q -m 'seed'
    git -C "$seed" remote add origin "$remote"
    git -C "$seed" push -q origin master

    git clone -q "$remote" "$work"
    git clone -q "$remote" "$other"
    configure_repo "$work"
    configure_repo "$other"
    install_hook "$remote" "$reject_limit"
}

configure_repo() {
    git -C "$1" config user.name 'Dashboard Test'
    git -C "$1" config user.email 'dashboard-test@example.invalid'
    git -C "$1" config core.autocrlf false
}

install_hook() {
    local repo=$1 limit=$2 hook="$1/hooks/pre-receive"
    printf '%s\n' "$limit" >"$repo/dashboard-reject-limit"
    rm -f -- "$repo/dashboard-reject-count"
    cat >"$hook" <<'HOOK'
#!/bin/sh
state=${GIT_DIR:-$PWD}
limit=$(cat "$state/dashboard-reject-limit" 2>/dev/null || echo 0)
count=$(cat "$state/dashboard-reject-count" 2>/dev/null || echo 0)
if [ "$count" -lt "$limit" ]; then
    count=$((count + 1))
    printf '%s\n' "$count" >"$state/dashboard-reject-count"
    printf 'dashboard test hook: rejected push %s of %s\n' "$count" "$limit" >&2
    exit 1
fi
exit 0
HOOK
    chmod +x -- "$hook"
}

run_script() {
    (
        cd -- "$work"
        GEN_LOG="$generator_log" PATH="$fake_bin:$PATH" \
            bash "$under_test" --remote origin --branch master "$@" 2>&1
    )
}

run_and_capture() {
    set +e
    output=$(run_script "$@")
    status=$?
    set -e
}

remote_show() {
    git -C "$remote" show "master:$1" 2>/dev/null || true
}

reject_count() {
    cat "$remote/dashboard-reject-count" 2>/dev/null || echo 0
}

case_reject_once() {
    new_case reject-once 1
    run_and_capture
    expect_zero "$status" 'reject-once exits 0'
    expect_contains "$output" 'dashboard-commit: pushed' 'reject-once reports the pushed commit'
    expect_equal "$(reject_count)" 1 'reject-once was rejected once'
    expect_contains "$(remote_show docs/STATUS.md)" 'generated-status 5' \
        'reject-once reran status-refresh after the rebase and pushed its output'
    expect_contains "$(remote_show README.md)" 'generated-readme 4' \
        'reject-once reran dashboard.py after the rebase and pushed its output'
    expect_contains "$(remote_show docs/status.svg)" 'generated-svg 6' \
        'reject-once reran progress.py after the rebase and pushed its output'
    expect_equal "$(wc -l <"$generator_log" | tr -d ' ')" 6 \
        'reject-once ran the three generators twice'
    expect_equal "$(git -C "$work" status --porcelain)" '' 'reject-once leaves a clean tree'
}

case_reject_always() {
    new_case reject-always 99
    local before
    before=$(git -C "$remote" rev-parse master)
    run_and_capture --attempts 3
    expect_nonzero "$status" 'reject-always exits non-zero'
    expect_contains "$output" 'dashboard-commit: push to origin/master failed after 3 attempts' \
        'reject-always fails with a named error, not a bare bash abort'
    expect_equal "$(reject_count)" 3 'reject-always is bounded to three push attempts'
    expect_equal "$(git -C "$remote" rev-parse master)" "$before" \
        'reject-always leaves the remote unchanged'
}

case_rebase_conflict() {
    new_case rebase-conflict 0

    printf 'other status\n' >"$other/docs/STATUS.md"
    git -C "$other" add -- docs/STATUS.md
    git -C "$other" commit -q -m 'other: change the status file'
    git -C "$other" push -q origin master
    local other_sha
    other_sha=$(git -C "$remote" rev-parse master)

    run_and_capture
    expect_nonzero "$status" 'rebase-conflict exits non-zero'
    expect_contains "$output" 'dashboard-commit: push to origin/master rejected (attempt 1/3)' \
        'rebase-conflict starts from a rejected push'
    expect_contains "$output" 'dashboard-commit: rebase onto origin/master failed' \
        'rebase-conflict names the failed rebase'
    expect_contains "$output" 'dashboard-commit: conflicted paths:' \
        'rebase-conflict prints the conflicted-path diagnostic'
    expect_contains "$output" 'docs/STATUS.md' 'rebase-conflict names the conflicted file'
    expect_contains "$output" 'dashboard-commit: git status:' 'rebase-conflict prints git status'
    expect_equal "$(git -C "$work" diff --name-only --diff-filter=U)" '' \
        'rebase-conflict aborts the rebase'
    if [[ -d "$work/.git/rebase-merge" || -d "$work/.git/rebase-apply" ]]; then
        fail 'rebase-conflict left a rebase in progress'
    else
        pass 'rebase-conflict leaves no rebase in progress'
    fi
    expect_equal "$(git -C "$remote" rev-parse master)" "$other_sha" \
        'rebase-conflict leaves the remote at the other commit'
}

case_reject_once
case_reject_always
case_rebase_conflict

if ((failures > 0)); then
    printf 'FAIL: dashboard-commit: %d check(s) failed\n' "$failures" >&2
    exit 1
fi
printf 'PASS: dashboard-commit: 3 cases (reject-once, reject-always, rebase-conflict)\n'
