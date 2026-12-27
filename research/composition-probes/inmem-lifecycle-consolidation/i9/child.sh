#!/usr/bin/env bash
# ARM@child.sh for bench-inmem-lent-gap-i9 and bench-inmem-lifecycle-i9 (README.md).
#
# An arm is BUILD.API.SINK.STATE.CPUS, one `cell` run. CPUS is `all` (unrestricted), `core` (CPUs
# 0 to 9, one a core, as History pins ten threads) or `own` (four threads on CPUs 0 to 3, more
# threads unrestricted). Three more run the historical harnesses themselves: `history` is 0.5.38's
# ab mibz2-inmem-lent, pinned; `history-idle` is the same after 2 s of sleep, since History's own
# runs started from a settled machine and not from spinning CPUs; `clock` is #3789's clock.rs on
# its own source. `dispatch ARM THREADS` times nothing: it prints the pool's workers a public arm
# gets on the i9, 0 for the stream decoder, which `cell` refuses to time.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    dispatch) [[ $# == 3 ]] || exit 2; arm=$2; threads=$3 ;;
    *) exit 2 ;;
esac
cache="$root/target/inmem-lifecycle-consolidation"
case $arm in
    history | history-idle) build=v38-D ;;
    clock) build=rank-D ;;
    *)
        [[ $arm =~ ^((stock|cand|v38|rank)-(D|J))\.(internal|public)\.(ends|hash)\.(fresh|warm)\.(all|core|own)$ ]] || exit 2
        build=${BASH_REMATCH[1]} api=${BASH_REMATCH[4]} sink=${BASH_REMATCH[5]}
        state=${BASH_REMATCH[6]} cpus=${BASH_REMATCH[7]} ;;
esac
if [[ $1 == validate ]]; then
    mkdir -p "$cache"
    python3 -B "$here/arms.py" "$build" "$cache" >&2
    exec "$cache/$build/ab" validate --arms mibz2-inmem-lent
fi
# The timed cells take the public dispatch. validate.py alone, on a machine where that is not the
# pool, forces it.
[[ ${CELL_DRY:-} == 1 ]] || unset CELL_WORKERS
# #3789's source keeps its pool for processes that may use both CPUs of a core. Its one public arm
# on one CPU a core is given the nine workers that 0.5.38 picks there.
[[ $arm != rank-D.public.*.core ]] || export CELL_WORKERS=9
if [[ $1 == dispatch ]]; then
    case $cpus:$threads in
        core:10) allowed=(10 10) ;;
        own:4) allowed=(4 4) ;;
        all:10 | own:10) allowed=(10 20) ;;
        *) exit 2 ;;
    esac
    exec "$cache/$build/cell" dispatch "$threads" "${allowed[@]}"
fi
one=$file
case $file in
    *.made) file="$cache/$(basename "$file" .made).bz2" ;;
esac
[[ -f $file ]] || exit 2
case $arm in
    history | history-idle)
        [[ $arm == history || ${CELL_DRY:-} == 1 ]] || sleep 2
        exec taskset -c 0-9 "$cache/$build/ab" child mibz2-inmem-lent "$threads" "$file"
        ;;
    clock)
        # It joins the four copies itself, and checks its bytes with another hash than ab's: the
        # digest it proves is renamed to ab's of the same bytes, and its `wall` and `cpu` are the
        # timed span's. `cpu` here is the whole process's, as cell.rs explains.
        [[ $one == *wikidata-x4.made ]] || exit 2
        line=$("$cache/$build/clock" "$threads" "$root/corpora/wikidata.bz2" 100)
        [[ $line =~ ^\{\"wall\":([0-9.]+),(.*)\"hash\":\"8ce2b0adf3117fb8-0000000000042fc4\"\}$ ]] || exit 3
        wall=${BASH_REMATCH[1]} rest=${BASH_REMATCH[2]}
        # user and system time of the finished clock, in ticks of 10 ms (a subshell would see none)
        read -ra stat < "/proc/$$/stat"
        ticks=$((stat[15] + stat[16]))
        printf -v cpu '%d.%02d' $((ticks / 100)) $((ticks % 100))
        printf '{"wall":%s,"api_s":%s,"cpu":%s,"api_%s"hash":"0bb184f44d120804","err":""}\n' \
            "$wall" "$wall" "$cpu" "${rest#\"}"
        exit ;;
esac
case $cpus in
    all) pin=() ;;
    core) pin=(taskset -c 0-9) ;;
    own) if [[ $threads == 4 ]]; then pin=(taskset -c 0-3); else pin=(); fi ;;
esac
exec "${pin[@]}" "$cache/$build/cell" "$api" "$sink" "$state" "$threads" "$file"
