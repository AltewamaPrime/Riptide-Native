#!/usr/bin/env bash
# Commit and push the generated dashboard files, rebasing and regenerating on rejection.
#
# The dashboard workflow runs this from a checkout of master. It refreshes
# README.md and docs/status.svg from docs/STATUS.md, commits the generated files
# when they change, and pushes. A concurrent merge can reject the push; the
# script then rebases onto the remote branch, re-runs the generators so the bot
# commit reflects the new tip, re-stages their output, and retries a bounded
# number of times. A rebase conflict prints the conflicted paths and aborts the
# rebase before the script exits.
set -euo pipefail

commit_message='docs: refresh README dashboard and progress'
generated_paths=(docs/STATUS.md README.md docs/status.svg)
remote=origin
branch=master
attempts=3

usage() {
    cat <<'EOF'
Usage: dashboard-commit.sh [--remote REMOTE] [--branch BRANCH] [--attempts N]

Refresh README.md and docs/status.svg, commit the generated files when they
change, and push them. A rejected push is rebased onto the remote branch, the
generators are re-run, and the push is retried up to N times (default 3).
EOF
}

die() { printf 'dashboard-commit: %s\n' "$*" >&2; exit 1; }

while (($# > 0)); do
    case $1 in
        --remote)
            (($# >= 2)) || die '--remote needs a value'
            remote=$2
            shift 2
            ;;
        --branch)
            (($# >= 2)) || die '--branch needs a value'
            branch=$2
            shift 2
            ;;
        --attempts)
            (($# >= 2)) || die '--attempts needs a value'
            attempts=$2
            shift 2
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            die "unknown argument: $1"
            ;;
    esac
done

[[ $attempts =~ ^[1-9][0-9]*$ ]] || die "--attempts must be a positive integer: $attempts"

repo_root=$(git rev-parse --show-toplevel 2>/dev/null) || die 'not inside a git checkout'
cd -- "$repo_root"

snapshot_date() {
    local epoch
    epoch=$(git log -1 --format=%ct -- docs/STATUS.md) ||
        die 'docs/STATUS.md has no commit to date the snapshot from'
    [[ -n $epoch ]] || die 'docs/STATUS.md has no commit to date the snapshot from'
    date -u -d "@$epoch" +%F || die 'cannot format the STATUS snapshot date'
}

run_generators() {
    python3 tools/dashboard.py --readme README.md || die 'dashboard.py failed'
    local snapshot
    snapshot=$(snapshot_date) || exit 1
    python3 tools/status-refresh.py --snapshot-date "$snapshot" ||
        die 'status-refresh.py failed'
    python3 tools/progress.py --status docs/STATUS.md --svg docs/status.svg \
        --readme README.md --snapshot-date "$snapshot" || die 'progress.py failed'
    git add -- "${generated_paths[@]}" || die 'cannot stage the generated files'
}

configure_identity() {
    git config user.name 'github-actions[bot]' ||
        die 'cannot configure the dashboard commit identity'
    git config user.email '41898282+github-actions[bot]@users.noreply.github.com' ||
        die 'cannot configure the dashboard commit identity'
}

print_conflict_diagnostic() {
    local conflicts
    conflicts=$(git diff --name-only --diff-filter=U || true)
    printf 'dashboard-commit: rebase onto %s/%s failed\n' "$remote" "$branch" >&2
    if [[ -n $conflicts ]]; then
        printf 'dashboard-commit: conflicted paths:\n%s\n' "$conflicts" >&2
    fi
    printf 'dashboard-commit: git status:\n' >&2
    git status --short >&2 || true
}

run_generators
if git diff --cached --quiet -- "${generated_paths[@]}"; then
    echo 'dashboard-commit: generated README blocks are current'
    exit 0
fi

configure_identity
git commit -m "$commit_message" || die 'cannot commit the generated files'

for ((attempt = 1; attempt <= attempts; attempt++)); do
    if git push "$remote" "HEAD:$branch"; then
        printf 'dashboard-commit: pushed %s to %s/%s\n' \
            "$(git rev-parse --short HEAD)" "$remote" "$branch"
        exit 0
    fi
    if ((attempt == attempts)); then
        break
    fi
    printf 'dashboard-commit: push to %s/%s rejected (attempt %d/%d); rebasing and regenerating\n' \
        "$remote" "$branch" "$attempt" "$attempts" >&2
    git fetch "$remote" "$branch" || die "cannot fetch $remote/$branch"
    if ! git rebase "$remote/$branch"; then
        print_conflict_diagnostic
        git rebase --abort >/dev/null 2>&1 || true
        exit 1
    fi
    run_generators
    if ! git diff --cached --quiet -- "${generated_paths[@]}"; then
        if [[ $(git log -1 --format=%s) == "$commit_message" ]]; then
            git commit --amend --no-edit || die 'cannot amend the dashboard commit'
        else
            git commit -m "$commit_message" || die 'cannot commit the regenerated files'
        fi
    fi
done

die "push to $remote/$branch failed after $attempts attempts"
