#!/usr/bin/env bash
# Local gate for platforms that do not run a hosted CI.
#
# Runs the formatting, clippy, feature-slice and test gates in one command. A
# single test failure is retried in isolation, because a shared host can make a
# timing-sensitive assertion fail under load; a failure that reproduces in the
# retry is a regression. Pass --strict to treat the first failure as final.

set -u
DIR=$(realpath "$0") && DIR=${DIR%/*}
cd "$DIR"

strict=0
miri=0
for arg in "$@"; do
  case "$arg" in
    --strict) strict=1 ;;
    --miri) miri=1 ;;
    -h | --help)
      cat <<'TXT'
usage: ./gate.sh [--strict] [--miri]

  --strict  a single test failure fails the gate without an isolated retry
  --miri    also run the per-package Miri suite (slow)
TXT
      exit 0
      ;;
    *)
      echo "unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

load_start=$(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null || echo "unknown")
echo "gate start, load $load_start"

run() {
  echo "+ $*"
  "$@"
}

run cargo +nightly fmt --all -- --check || exit 1
run cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths || exit 1
run bun tool/sliceCheck.js || exit 1
if [ "$miri" = 1 ]; then
  run bun tool/miriTest.js || exit 1
fi

if run ./test.sh --no-fail-fast; then
  echo "gate pass, load $(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null || echo unknown)"
  exit 0
fi

load_fail=$(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null || echo "unknown")
echo "test gate failed, load $load_fail"
if [ "$strict" = 1 ]; then
  echo "strict mode: treating the first failure as a regression"
  exit 1
fi

echo "isolated retry of the failed tests"
if run cargo nextest run --all-features --failed --test-threads 1; then
  echo "gate pass after retry: the first failure did not reproduce, record it as a flake with load $load_fail"
  exit 0
fi
echo "gate fail: the failure reproduced in isolation"
exit 1
