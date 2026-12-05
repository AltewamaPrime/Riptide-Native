#!/usr/bin/env bash
# tools/tool-coverage.test.py maps foo.sh to foo.tests.sh, while issue #744
# names the acceptance command with foo.test.sh. Keep one test implementation
# behind both entry points.
set -euo pipefail
exec bash "$(dirname -- "${BASH_SOURCE[0]}")/dashboard-commit.test.sh" "$@"
