#!/usr/bin/env bash
# One isolated attempt, with no change to workstation settings or the queue.
set -euo pipefail
cd "$(dirname "$0")/../../.."
d=research/cost-map/demand
case "${1:-}" in
    dry) ;;
    physical) (cd "$d" && python3 -B -c 'import study; study.check_machine(study.measure.machine())') ;;
    *) echo 'usage: run.sh dry|physical' >&2; exit 2 ;;
esac
mkdir -p target
work=$(mktemp -d "$PWD/target/planner-demand-XXXXXX")
export MIBZ2_DEMAND_WORK="$work"
finish_demand_attempt() {
    local status=$?
    trap - EXIT
    if ((status)) || [[ ! -s "$out/outcome.txt" ]]; then
        echo "VOID incomplete attempt (status $status)" > "$out/outcome.txt"
        status=1
    fi
    cat "$out/outcome.txt"
    exec 1>&3 2>&4
    wait "$tee_pid" || status=1
    bash bench/bundle.sh "$out"
    exit "$status"
}

if [[ $1 == physical ]]; then
    out="$work/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    tee_pid=$!
    trap finish_demand_attempt EXIT
    git rev-parse HEAD > "$out/commit.txt"
    lscpu > "$out/lscpu.txt"
fi
echo "Planner study work directory $work"
bench=$(cd "$d" && python3 -B -c 'from prepare import BENCH; print(BENCH)')
git cat-file -e 'v0.5.42^{commit}' 2>/dev/null || git fetch --no-tags origin tag v0.5.42
git cat-file -e "$bench^{commit}" 2>/dev/null || git fetch --no-tags origin "$bench"
python3 -B "$d/prepare.py"
if [[ $1 == dry ]]; then
    python3 -B research/cost-map/test_release_account.py
    python3 -B "$d/study.py" --dry
    exit
fi

timeout --kill-after=10s 1800s python3 -Bu "$d/study.py" --physical "$out"
python3 -B "$d/readback.py" "$out" > "$out/verified.json"
