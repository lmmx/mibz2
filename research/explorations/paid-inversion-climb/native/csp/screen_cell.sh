#!/bin/sh
# One timed hole_replay cell of the CSP screen (native/csp/SCREEN.md).
# usage: screen_cell.sh NAME BINARY CORPUS ROUNDS [hole_replay options...]   (tier L, run from the repo root)
# Holds the campaign timing lock for the whole cell, waits (holding it) until the one-minute load
# average is below 1.0, pins the replay to one core (CORE, default 3) and writes
# native/csp/runs/NAME.out: '#' provenance lines (command, binary sha256, UTC time, load average and
# the /proc/stat cpu line at start and end; the stat lines were added after cell 1), the replay's JSON
# lines and '#' summary, '#' exit.
set -eu
NAME=$1; BIN=$2; CORPUS=$3; ROUNDS=$4; shift 4
RUNS=research/explorations/paid-inversion-climb/native/csp/runs
CORE=${CORE:-3}
OUT=$RUNS/$NAME.out
[ ! -e "$OUT" ] || { echo "$OUT exists" >&2; exit 1; }
export NAME BIN CORPUS ROUNDS CORE OUT
exec flock /home/user/scratch/pic/timing.lock sh -c '
  set -u
  waited=0
  while :; do
    l=$(cut -d" " -f1 /proc/loadavg)
    awk -v l="$l" "BEGIN{exit !(l < 1.0)}" && break
    echo "load $l >= 1.0, waiting 60 s" >&2; waited=$((waited + 60)); sleep 60
  done
  {
    echo "# cmd: taskset -c $CORE $BIN $CORPUS L $ROUNDS $*"
    echo "# bin sha256: $(sha256sum "$BIN" | cut -d" " -f1)"
    echo "# start $(date -u +%Y-%m-%dT%H:%M:%SZ) loadavg $(cat /proc/loadavg) waited_s $waited core $CORE"
    echo "# stat start $(head -1 /proc/stat)"
  } > "$OUT"
  set +e
  taskset -c "$CORE" "$BIN" "$CORPUS" L "$ROUNDS" "$@" >> "$OUT" 2> "$OUT.err"
  rc=$?
  set -e
  echo "# stat end $(head -1 /proc/stat)" >> "$OUT"
  echo "# end $(date -u +%Y-%m-%dT%H:%M:%SZ) loadavg $(cat /proc/loadavg)" >> "$OUT"
  echo "# exit $rc" >> "$OUT"
  [ -s "$OUT.err" ] || rm -f "$OUT.err"
  exit $rc
' sh "$@"
