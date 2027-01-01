# bench/occupancy.sh, exactly as CI runs it, with any arguments passed on unchanged:
#   just bench-occupancy
#   just bench-occupancy --threads 1,2,4,8,12,16,20
# It writes occupancy-<UTC time>.json, the file to share.

# Where the parallel decoder's time goes at each thread count (#39), on the pinned corpus
[positional-arguments]
bench-occupancy *args:
    bash bench/occupancy.sh "$@"

# bench/imc.py: the machine's inventory, 30 s of idle readings, a memcpy calibration, then
# the core and memory-controller counters at 1, 6, 8 and 10 threads, each reading beside an
# idle reading of its own. Needs perf and sudo. It writes imc-<UTC time>.json to share.
#   just bench-imc
#   just bench-imc --note "fresh boot, nothing open" --threads 1,4,6,8,10
#   just bench-imc idle calibrate

# The memory controller's and the cores' counters around the decode (#39)
[positional-arguments]
bench-imc *args:
    bash bench/corpus.sh
    python3 bench/imc.py "$@"

# bench-imc (its arguments passed on), then bench-occupancy at 6, 8 and 10 threads; it
# writes imc-<UTC time>.json and occupancy-<UTC time>.json.
#   just bench-quiet --note "fresh boot, nothing open"

# On a quiet machine: the counters, then the occupancy curve at 6, 8 and 10 threads
[positional-arguments]
bench-quiet *args:
    bash bench/corpus.sh
    python3 bench/imc.py "$@"
    bash bench/occupancy.sh --threads 6,8,10

# bench/thermal.py: turbostat's busy clock, package temperature and power sampled
# throughout; the occupancy runs at 6 and 8 threads each joined to the samples taken while
# they ran, then 90 s of back-to-back decodes at 4, 6, 8 and 20 threads, each after 30 s of
# idle, as a release decodes. Needs turbostat (linux-tools) and sudo. It writes
# thermal-<UTC time>.json (and the occupancy file) to share.
#   just bench-thermal
#   just bench-thermal --occupancy 6 --threads 4,5,6 --seconds 120
#   just bench-thermal sustained --note "fresh boot"

# The clock, temperature and power beside the decode, and sustained throughput (#39)
[positional-arguments]
bench-thermal *args:
    bash bench/corpus.sh
    python3 bench/thermal.py "$@"

# bench/regimes.py: the same decode run as the occupancy instrument runs it (plain), under
# perf stat as this user, and under sudo perf stat as bench-imc's core step does, each with
# the instrument's 0.15 s gap before a run and with none, interleaved by round. Each run's
# wall time, and where perf counts it its clock (cycles / ref-cycles) and IPC. It writes
# regimes-<UTC time>.json to share.
#   just bench-regimes
#   just bench-regimes --threads 8 --rounds 20

# Which way of running the decode gives the slow runs, and at what clock (#39)
[positional-arguments]
bench-regimes *args:
    bash bench/corpus.sh
    python3 bench/regimes.py "$@"

# bench/scaling.py: examples/ab.rs's mibz2, pbz2 and lbzip2 arms on the benchmark's
# Wikidata corpus at 2, 4, 6, 8, 10 and 20 threads, interleaved by round, back to back (no
# idle wait before a run); each arm's throughput and its scaling against its own 4-thread
# runs, paired by round. It writes scaling-<UTC time>.json (and ab's .jsonl) to share.
#   just bench-scaling
#   just bench-scaling --threads 2,4,5,6,8 --rounds 10

# Whether mibz2's scaling knee is the decoder's or the machine's: other decoders beside it (#39)
[positional-arguments]
bench-scaling *args:
    bash bench/corpus.sh
    cargo build --release --example ab
    python3 bench/scaling.py "$@"

# bench/coop_decoder.py: the cooperative decoder's full-decoder A/B against its release
# gates. examples/ab.rs runs the Wikidata corpus from disk to hashed output (every CRC
# checked): today's decoder, cooperative teams of 2 and 3, and the policy the release would
# make the default (mibz2-auto), at 4, 6, 8 and 10 threads and all CPUs, 20 rounds
# interleaved, unpinned; then a pass limited to 4 physical cores, where the policy must
# pick today's decoder and be no slower. About 10 minutes; close the browser and other
# busy programs first. Upload coop-decoder-*.md, coop-decoder-*.json and the .jsonl files.
#   just bench-coop-decoder

# The cooperative decoder against today's, end to end, with its release gates
[positional-arguments]
bench-coop-decoder *args:
    bash bench/corpus.sh
    cargo build --release --example ab
    python3 bench/coop_decoder.py "$@"

# bench/variants.py: released versions (v0.1.1-v0.1.5) and walk settings on this build
# (16 or 8 lanes; prefetch off, into L2, non-temporal), each built in its own worktree,
# checked to give this build's bytes, then run beside this build at 2, 4, 6, 8 and 10
# threads, interleaved by round, back to back. Each one's scaling against its own 4-thread
# runs and its throughput against this build's. It writes variants-<UTC time>.json.
#   just bench-variants
#   just bench-variants --variants v0.1.2,v0.1.3,lanes8,pf-off --rounds 8
#   just bench-variants --variants v0.1.4,pairwalk,v0.1.5 --threads 1,4,6,8,10 --rounds 10

# The one-pass build (docs/journal/2026-10-29-one-pass-build.md, pre-registered): this
# build against v0.2.0, whose source differs from it by that change alone, at 1-10 threads,
# paired by round. At 1-4 threads the default plan is a block a worker (`bwt::build`); from
# 6 it plans teams, whose fused build is untouched, so those rows are the control. About
# 5 minutes. Upload variants-*.json, its .jsonl and the console.
#   just bench-one-pass 2>&1 | tee one-pass-console.log
bench-one-pass rounds="10":
    git rev-parse -q --verify 'v0.2.0^{commit}' > /dev/null || git fetch origin tag v0.2.0 --no-tags
    just bench-variants --variants v0.2.0 --threads 1,2,4,6,8,10 --rounds {{rounds}} --note "one-pass build against v0.2.0"

# Which of mibz2's own changes moved its scaling knee: versions and walk settings (#39, #52)
[positional-arguments]
bench-variants *args:
    bash bench/corpus.sh
    cargo build --release --example ab
    python3 bench/variants.py "$@"

# bench/contend.py: N copies of examples/phases.rs at once (1, 2, 4, 6, 8, 10), each pinned
# to a physical core of its own, sharing the L3 and memory as N workers do: each stage's
# time a byte (scanner, MTF, build, walk, assembly, RLE1, CRC) against one copy alone. It
# writes contend-<UTC time>.json to share.
#   just bench-contend
#   just bench-contend --copies 1,4,8 --reps 3

# Which of the decode's stages slow down as more decodes share the machine (#39)
[positional-arguments]
bench-contend *args:
    bash bench/corpus.sh
    cargo build --release --example phases
    python3 bench/contend.py "$@"

# The workstation session of #39's last questions, in order: the unmultiplexed counter
# groups at 4-10 threads, the stages under contention, and the walk gates (at most 2, 3, 4
# or 6 workers in the T-vector phase at once) beside this build. About 10-15 minutes;
# needs sudo for perf. Upload imc-*.json, contend-*.json and variants-*.json(l).
#   just bench-session --note "quiet, recent reboot"
[positional-arguments]
bench-session *args:
    bash bench/corpus.sh
    cargo build --release --example ab --example phases
    python3 bench/imc.py core --events grouped --threads 4,6,8,10 --reps 3 --settle 0 "$@"
    python3 bench/contend.py "$@"
    python3 bench/variants.py --variants gate2,gate3,gate4,gate6 --threads 4,6,8,10 "$@"

# bench/blocks.py: the benchmark's content recompressed at -1, -3, -6 and -9 (lbzip2), each
# decoded by mibz2 at 2, 4, 6, 8 and 10 threads back to back: whether the best worker
# count moves as the blocks (and so every worker's T-vector) shrink. It writes
# blocks-<UTC time>.json (and ab's .jsonl per level) to share.
#   just bench-blocks --note "quiet, recent reboot"

# Whether the scaling knee follows the block size: the same content at -1 to -9 (#39, #65)
[positional-arguments]
bench-blocks *args:
    bash bench/corpus.sh
    cargo build --release --example ab
    python3 bench/blocks.py "$@"

# The footprint ledger (src/trace.rs, docs/ledger.md) for the pinned corpus: what the
# parallel decoder reserves, holds live and reads at random, by category, at each thread
# count, from the code alone (no run). bench-occupancy prints it with the measured figures.
#   just bench-ledger
#   just bench-ledger --threads 1,2,4,10

# The parallel decoder's footprint, by category, from its arithmetic (#39, #65)
[positional-arguments]
bench-ledger *args:
    bash bench/corpus.sh
    target/release/examples/occupancy corpora/wikidata.bz2 --ledger "$@"

# bench/fingerprint.py: the contention fingerprint. mibz2 at 1 thread, pinned to one
# physical core, alone and beside a competitor on another core: a register-only loop (the
# control), a random read-modify-write bubble of half the effective cache, a streaming copy
# over 2 x 64 MB, and a second copy of itself, in randomized interleaved rounds, after a
# calibration on this machine (a pointer chase gives the effective cache; each stressor
# is checked). Each condition's slowdown against solo and against the control, or
# INCONCLUSIVE with the reason. About 1-2 minutes. It writes fingerprint-<UTC time>.json
# and .md to share.
#   just bench-fingerprint
#   just bench-fingerprint --rounds 12 --sibling
#   just bench-fingerprint --victim head=target/release/examples/ab --victim v0.1.5=/path/to/ab

# Whether the decoder slows unusually beside a co-runner on another core
[positional-arguments]
bench-fingerprint *args:
    bash bench/corpus.sh
    cargo build --release --example ab --example stress
    python3 bench/fingerprint.py "$@"

# bench/compete.sh: mibz2 against bz2ngrs on one physical core (research only: the whole
# decoders with libbzip2, libbz2-rs and bz2-ng's C beside them, then the two inverse BWTs
# phase by phase on the same blocks, then perf's hottest symbols). About 10 minutes. It
# writes compete-<UTC time>.md (and its .jsonl and .kernels.jsonl) to share.
#   just bench-compete
#   just bench-compete --rounds 7 --passes 6 --no-perf

# A competitor study: mibz2 against bz2ngrs, one core (docs/journal/2026-10-29-bz2ngrs.md)
[positional-arguments]
bench-compete *args:
    bash bench/corpus.sh
    bash bench/compete.sh "$@"

# bench/pmu_probe.py, as the PMU probe workflow runs it on CI: the CPU, its caches and
# quota, perf's permissions and the PMUs registered, then each candidate counter tried on
# its own over a short busy loop. Needs perf and sudo. It writes pmu-probe.json to share.
#   just bench-pmu-probe
#   just bench-pmu-probe --out pmu-probe-i9.json

# What this machine's performance counters can measure (diagnostic only)
[positional-arguments]
bench-pmu-probe *args:
    python3 bench/pmu_probe.py "$@"

# Release scaling (the History page's Release scaling view): NEW against OLD and lbzip2, from
# 1 thread to every CPU, in paired rounds on the bench's Wikidata sample (and any FILES).
# Builds both releases in target/release-scaling/, then records the run in
# bench/release-scaling/<date>-<machine>-<release>/ for a pull request. Needs lbzip2.
# With no NEW, it is the current release (newest stable vX.Y.Z or py-X.Y.Z tag); with no OLD, the release
# before NEW. The release runbook (docs/RELEASING.md) runs it bare after every release.
#   just bench-release-scaling
#   just bench-release-scaling v0.2.4 v0.2.1 10 "1,4,10,20" /path/to/big.bz2
# The held spinner (bench 3.8.0, `ab run --hold-cpu auto --hold-max-threads 10`): around
# every run of 10 threads or fewer, one CPU the run leaves free is held busy, so no decode
# starts on an idle machine (cold-start/20261110T102700Z). The runs are NEW's harness, so it
# is on only where NEW's `ab` has the option (a release or commit from bench 3.8.0 on), and
# the console says which; both arms run under the same spinner, the pairing untouched. Each
# held run's record carries `held_spinner`. HOLD_CPU=off turns it off; HOLD_CPU=N holds CPU N.

# Two releases and lbzip2 on this machine, up to its full thread count
bench-release-scaling NEW="" OLD="" ROUNDS="10" THREADS="" *FILES="":
    #!/usr/bin/env bash
    set -euo pipefail
    # Release tags only: a fetch of every tag fails ("would clobber existing tag") once a
    # ready/<recipe> tag has moved on origin, as ready tags do (bench/workstation-queue.txt).
    git fetch -q origin '+refs/tags/v*:refs/tags/v*' '+refs/tags/py-*:refs/tags/py-*'
    # A Python release can publish before its crate tag exists. Never silently select
    # the preceding crate release; matching v/py aliases count as one version.
    selection=$(python3 bench/release_scaling.py select --new "{{NEW}}" --old "{{OLD}}")
    read -r NEW OLD NEW_LABEL OLD_LABEL <<< "$selection"
    W=$PWD/target/release-scaling
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-release-scaling: $NEW against $OLD"
    NEW_COMMIT=$(git rev-parse --verify "$NEW^{commit}")
    OLD_COMMIT=$(git rev-parse --verify "$OLD^{commit}")
    echo "release commits: $NEW_COMMIT $OLD_COMMIT"
    for v in "$NEW" "$OLD"; do
      [ -d "$W/build-$v" ] || git worktree add -q --detach "$W/build-$v" "$v"
      (cd "$W/build-$v" && cargo build -q --release --example ab --example windows)
    done
    NEWAB=$W/build-$NEW/target/release/examples/ab
    OLDAB=$W/build-$OLD/target/release/examples/ab
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$W/build-$NEW/target/release/examples/windows" "$W/wikidata.bz2"
    threads="{{THREADS}}"
    [ -n "$threads" ] || threads=$(python3 -c "import os; n = os.cpu_count(); print(','.join(map(str, sorted(t for t in {1, 2, 4, 8, 12, 16, n // 2, n} if t <= n))))")
    "$NEWAB" env > "$W/env.json"
    lscpu > "$W/lscpu.txt"
    rm -f "$W/runs.jsonl"
    # Which harness drives. NEW's `ab` validates an external ARM@EXE with the `ab validate/1`
    # protocol, which a release before 0.5.29 does not speak (its `validate` prints usage and
    # exits 0). bench/legacy_ab.py then has OLD's own driver run both builds as ARM@EXE
    # children (the bench.yml LEGACY_AB_BASE path) after probing both for the same output,
    # and refuses every other unsupported arm before any run. `mibz2` is relabelled after.
    plan=$(python3 bench/legacy_ab.py plan "$NEWAB" "$OLDAB" mibz2 --work "$W") \
      || { echo "bench-release-scaling: the two releases' harnesses cannot be compared"; exit 1; }
    read -r MODE DRIVER ARMS RELABEL <<< "$plan"
    echo "bench-release-scaling: $MODE comparison driven by $DRIVER"
    # (the held spinner where the driving harness has it: runs of 10 threads or fewer)
    hold=(); hold_cpu=${HOLD_CPU:-auto}
    if [ "$hold_cpu" = off ]; then
      echo "bench-release-scaling: held spinner off (HOLD_CPU=off)"
    elif grep -qa -- '--hold-max-threads' "$DRIVER"; then
      hold=(--hold-cpu "$hold_cpu" --hold-max-threads 10)
      echo "bench-release-scaling: held spinner on ($hold_cpu) around runs of 10 threads or fewer"
    else
      echo "bench-release-scaling: the driving ab has no --hold-cpu (before bench 3.8.0): no held spinner"
    fi
    # the settle before each run (bench/settle_policy.json, pinned family), only where the
    # driving ab has bench 3.10.0's windowed busy gate; an older driver keeps its own 2 s
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$DRIVER" --family pinned --threads "$threads")
    python3 bench/settle_policy.py describe --driver "$DRIVER" --family pinned --threads "$threads"
    # one paired run, lbzip2 an arm of the same rounds as in a current comparison
    "$DRIVER" run "$W/runs.jsonl" --arms "$ARMS,lbzip2" \
      --threads "$threads" --rounds {{ROUNDS}} --spread "${hold[@]}" "${settle[@]}" "$W/wikidata.bz2" {{FILES}}
    [ "$RELABEL" = - ] || python3 bench/legacy_ab.py relabel "$W/runs.jsonl" "$RELABEL" mibz2
    "$NEWAB" summary "$W/runs.jsonl" --ref mibz2 | tee "$W/summary.txt"
    lb=$(lbzip2 --version 2>&1 | head -1 | grep -oE '[0-9]+(\.[0-9]+)+' || true)
    files=(--file "wikidata=$W/wikidata.bz2")
    for f in {{FILES}}; do files+=(--file "$(basename "$f" .bz2)=$f"); done
    # The record goes under target/, not into the checkout: a file left in the working tree would make
    # the workstation queue refuse every later entry (bench/await-submit.sh needs a clean tree).
    # The coordinator commits recorded/ to bench/release-scaling/ from the bundle (RELEASING §5).
    rec=$(mktemp -d "$W/record.XXXXXX")
    python3 bench/release_scaling.py record "$rec" --runs "$W/runs.jsonl" \
      --env "$W/env.json" --lscpu "$W/lscpu.txt" --ref mibz2 \
      --arm "mibz2=$NEW_LABEL" --arm "mibz2@$OLDAB=$OLD_LABEL" \
      --arm "lbzip2=lbzip2 $lb" "${files[@]}"
    cp "$W/runs.jsonl" "$W/env.json" "$W/lscpu.txt" "$W/summary.txt" "$O/"
    mv "$rec/$(ls "$rec")" "$O/recorded" && rmdir "$rec"
    bash bench/bundle.sh "$O"

# Whole-output decode_parallel, the new release against the last (RELEASING §5, beside
# bench-release-scaling; owner direction 14 December 2026, #3350). Release scaling times the
# streaming reader (BzReader::parallel); this times `mibz2::decode_parallel` returning the whole
# output in one buffer (Python's mibz2.decompress), each release's own, from its own `ab`
# (`mibz2-whole`, from 0.5.26 on), with the same harness options, threads and rounds. The record
# goes to bench/release-decode-parallel/ and feeds History's Whole-output decode_parallel view
# (docs/scripts/bench_release_scaling.py), never the streaming curves.
#   just bench-release-decode-parallel
#   just bench-release-decode-parallel v0.5.27 v0.5.26 10 "1,4,10,20" /path/to/big.bz2
bench-release-decode-parallel NEW="" OLD="" ROUNDS="10" THREADS="" *FILES="":
    #!/usr/bin/env bash
    set -euo pipefail
    git fetch -q origin '+refs/tags/v*:refs/tags/v*' '+refs/tags/py-*:refs/tags/py-*'
    selection=$(python3 bench/release_scaling.py select --new "{{NEW}}" --old "{{OLD}}")
    read -r NEW OLD NEW_LABEL OLD_LABEL <<< "$selection"
    W=$PWD/target/release-scaling
    mkdir -p "$W"
    O=$W/decode-parallel-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-release-decode-parallel: $NEW against $OLD (whole-output decode_parallel)"
    echo "release commits: $(git rev-parse --verify "$NEW^{commit}") $(git rev-parse --verify "$OLD^{commit}")"
    for v in "$NEW" "$OLD"; do
      [ -d "$W/build-$v" ] || git worktree add -q --detach "$W/build-$v" "$v"
      (cd "$W/build-$v" && cargo build -q --release --example ab --example windows)
    done
    NEWAB=$W/build-$NEW/target/release/examples/ab
    OLDAB=$W/build-$OLD/target/release/examples/ab
    # (both releases' harness must have the whole-output arm: 0.5.26 on)
    for ab in "$NEWAB" "$OLDAB"; do
      grep -qa -- 'mibz2-whole' "$ab" || { echo "bench-release-decode-parallel: $ab has no mibz2-whole arm (before 0.5.26)"; exit 1; }
    done
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    [ -f "$W/wikidata.bz2" ] || python3 bench/wikidata.py build bench/wikidata.json "$dir" "$W/build-$NEW/target/release/examples/windows" "$W/wikidata.bz2"
    # RELEASE_DP_X4=1 (set by bench-release-decode-parallel-x4 only) adds Wikidata x4, four copies
    # of the corpus end to end (838,800,784 output bytes), as a second file beside the x1 one.
    extra=({{FILES}})
    if [ -n "${RELEASE_DP_X4:-}" ]; then
      [ -f "$W/wikidata-x4.bz2" ] || cat "$W/wikidata.bz2" "$W/wikidata.bz2" "$W/wikidata.bz2" "$W/wikidata.bz2" > "$W/wikidata-x4.bz2"
      extra=("$W/wikidata-x4.bz2" "${extra[@]}")
    fi
    threads="{{THREADS}}"
    [ -n "$threads" ] || threads=$(python3 -c "import os; n = os.cpu_count(); print(','.join(map(str, sorted(t for t in {1, 2, 4, 8, 12, 16, n // 2, n} if t <= n))))")
    "$NEWAB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    # Which harness drives: as bench-release-scaling. A release before 0.5.29 has no
    # `ab validate/1`, so its own driver runs both builds as mibz2-whole@EXE children after
    # bench/legacy_ab.py has probed both for the same output; any other unsupported arm
    # stops here.
    plan=$(python3 bench/legacy_ab.py plan "$NEWAB" "$OLDAB" mibz2-whole --work "$W") \
      || { echo "bench-release-decode-parallel: the two releases' harnesses cannot be compared"; exit 1; }
    read -r MODE DRIVER ARMS RELABEL <<< "$plan"
    echo "bench-release-decode-parallel: $MODE comparison driven by $DRIVER"
    hold=(); hold_cpu=${HOLD_CPU:-auto}
    if [ "$hold_cpu" != off ] && grep -qa -- '--hold-max-threads' "$DRIVER"; then
      hold=(--hold-cpu "$hold_cpu" --hold-max-threads 10)
    fi
    # RELEASE_DP_X4=1 measures the shipped call as a user's process runs it: unrestricted, every
    # online CPU (`--unpinned`, as the cooperative i9 plans do), not pinned to cores 0-9 with a
    # spinner held beside it. 0.5.31's direct contiguous placement is chosen only on that
    # unrestricted i9 cell (`pool_workers_here`), so the pinned release run never exercises it.
    # The settle before each run comes from bench/settle_policy.json (pinned or unpinned
    # family), only where the driving ab has bench 3.10.0's windowed busy gate; an older driver
    # (0.5.33's own and before) runs exactly as it always did.
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$DRIVER" --family pinned --threads "$threads")
    placement=(--spread "${hold[@]}" "${settle[@]}")
    family=pinned
    if [ -n "${RELEASE_DP_X4:-}" ]; then
      grep -qa -- '--unpinned' "$DRIVER" \
        || { echo "bench-release-decode-parallel: $DRIVER has no --unpinned (before 0.5.30)"; exit 1; }
      family=unpinned
      placement=(--settle 2 --unpinned --prespin-ms 100 --sysfs-state)
      mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$DRIVER" --family unpinned --threads "$threads")
      if [ "${#settle[@]}" -gt 0 ]; then
        # the 100 ms warm-up spin answered an idle gap; with none before any run it goes too
        if [ "$(python3 bench/settle_policy.py settle-free --driver "$DRIVER" --family unpinned --threads "$threads")" = yes ]; then
          placement=(--unpinned --sysfs-state "${settle[@]}")
        else
          placement=(--unpinned --prespin-ms 100 --sysfs-state "${settle[@]}")
        fi
      fi
    fi
    python3 bench/settle_policy.py describe --driver "$DRIVER" --family "$family" --threads "$threads"
    "$DRIVER" run "$O/runs.jsonl" --arms "$ARMS" \
      --threads "$threads" --rounds {{ROUNDS}} "${placement[@]}" "$W/wikidata.bz2" "${extra[@]}"
    [ "$RELABEL" = - ] || python3 bench/legacy_ab.py relabel "$O/runs.jsonl" "$RELABEL" mibz2-whole
    "$NEWAB" summary "$O/runs.jsonl" --ref mibz2-whole | tee "$O/summary.txt"
    # which route each cell took, from the threads the harness observed: the pool names its
    # workers mibz2-N beside mibz2-scan; direct placement's workers are unnamed (inferred, not asserted)
    python3 bench/release_scaling.py route "$O/runs.jsonl" | tee "$O/dispatch.txt"
    files=(--file "wikidata=$W/wikidata.bz2")
    for f in "${extra[@]}"; do files+=(--file "$(basename "$f" .bz2)=$f"); done
    rec=$(mktemp -d "$W/record.XXXXXX")
    python3 bench/release_scaling.py record "$rec" --runs "$O/runs.jsonl" \
      --env "$O/env.json" --lscpu "$O/lscpu.txt" --ref mibz2-whole \
      --arm "mibz2-whole=$NEW_LABEL" --arm "mibz2-whole@$OLDAB=$OLD_LABEL" "${files[@]}" \
      --note "${RELEASE_DP_X4:+Unrestricted (every online CPU, no held spinner). }Two release builds: $NEW_LABEL's and $OLD_LABEL's own decode_parallel, each from its own release's ab (mibz2-whole), paired round by round. Each time is ab's whole call: decode_parallel returning its buffer and the harness hashing it, in both arms alike."
    mv "$rec/$(ls "$rec")" "$O/recorded" && rmdir "$rec"
    bash bench/bundle.sh "$O"

# Whole-output decode_parallel on Wikidata x4 as well as x1: the same recipe, the same harness
# arm (`mibz2-whole`, the complete public call returning one contiguous Vec<u8>; ab records
# `api_s`, `wall`, `cpu` and `rss_kb` per paired round) and the same hold, with the corpus four
# times over (838,800,784 output bytes) added beside x1; the record keeps `wikidata` and
# `wikidata-x4` apart. It runs unrestricted (`--unpinned`: every online CPU, nothing held), the
# condition under which the shipped call chooses direct placement at all; the plain release
# recipe pins to cores 0-9 and never does. Ten threads are the primary cell; 20 brackets it. Its queue row is
# args=NEW,OLD with refs= exactly like bench-release-decode-parallel's, and its validator
# checks the same plan.
#   just bench-release-decode-parallel-x4 v0.5.31 v0.5.30
bench-release-decode-parallel-x4 NEW="" OLD="" ROUNDS="12" THREADS="10,20":
    RELEASE_DP_X4=1 just bench-release-decode-parallel "{{NEW}}" "{{OLD}}" "{{ROUNDS}}" "{{THREADS}}"

# The same unrestricted whole-output comparison as bench-release-decode-parallel-x4 (Wikidata x4
# and x1 at 10 and 20 threads), with the guard corpora of the Qbase screen beside them: text x8
# (the one cell where the staged qbase/fused ratio was 1.0277 [0.9969, 1.0595]), text and random,
# all checked in. One paired run per cell; the record keeps each corpus apart. args=NEW,OLD with
# refs= exactly as the x4 row's, and its validator checks the same plan (the files are not part
# of the plan: both arms read the same bytes).
#   just bench-release-decode-parallel-guards <candidate-commit> v0.5.32
bench-release-decode-parallel-guards NEW="" OLD="" ROUNDS="12" THREADS="10,20":
    RELEASE_DP_X4=1 just bench-release-decode-parallel "{{NEW}}" "{{OLD}}" "{{ROUNDS}}" "{{THREADS}}" \
      research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 \
      research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2 \
      research/pooled-division/corpora/random.bz2

# The pre-merge physical transfer screen of the Qbase production port (PERFORMANCE-POLICY §2c;
# docs/journal/2026-12-17-qbase-production-screen-registration.md). It is
# bench-release-decode-parallel-guards with the candidate being this checkout's own commit
# (the reviewed head of #3612 the ready signal names) against released v0.5.32, so no unmerged
# commit is passed as a release argument and nothing merges to satisfy the ancestry gate. The
# tag must still peel to the released commit, and the tree must be clean.
#   just bench-qbase-production-screen
bench-qbase-production-screen:
    #!/usr/bin/env bash
    set -euo pipefail
    git fetch -q origin '+refs/tags/v*:refs/tags/v*'
    [ "$(git rev-parse --verify v0.5.32^{commit})" = 5d90372e61ac18445aeae3bed08ead16aebf898e ] \
      || { echo "bench-qbase-production-screen: v0.5.32 is not 5d90372e61ac"; exit 1; }
    git diff --quiet HEAD -- . || { echo "bench-qbase-production-screen: the tree is not clean"; exit 1; }
    exec just bench-release-decode-parallel-guards "$(git rev-parse HEAD)" v0.5.32 12 "10,20"

# The public in-memory reader at a release (RELEASING §5; owner direction 14 December 2026, #3378):
# BzReader::parallel_in_memory (0.5.27 on) against its matched reference, BzReader::parallel
# over the same bytes in memory, each read through `Read` and lent through `fill_buf` (ab's
# mibz2-inmem, mibz2-inmem-lent, mibz2-mem, mibz2-mem-lent), on one copy of Wikidata and on
# four (wikidata-x4), at the release's thread grid, paired round by round, each time the
# reader's own span (last_byte_s - read_s: the input already in memory). A release whose own
# ab has no in-memory arms (0.5.27, tagged before them) is built with HARNESS's examples/ab.rs
# (default: this checkout's), which the console and the record name. The record goes to
# bench/release-in-memory/ and feeds History's In-memory reader view only.
#   just bench-release-in-memory
#   just bench-release-in-memory v0.5.27 10 "4,8,10,12,16,20"
bench-release-in-memory RELEASE="" ROUNDS="10" THREADS="" HARNESS="":
    #!/usr/bin/env bash
    set -euo pipefail
    git fetch -q origin '+refs/tags/v*:refs/tags/v*' '+refs/tags/py-*:refs/tags/py-*'
    selection=$(python3 bench/release_scaling.py select --new "{{RELEASE}}")
    read -r NEW OLD NEW_LABEL OLD_LABEL <<< "$selection"
    harness="{{HARNESS}}"
    [ -n "$harness" ] || harness=$(git rev-parse HEAD)
    W=$PWD/target/release-scaling
    mkdir -p "$W"
    O=$W/in-memory-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-release-in-memory: $NEW ($NEW_LABEL), the public in-memory reader against BzReader::parallel"
    echo "release commit: $(git rev-parse --verify "$NEW^{commit}")"
    B=$W/inmem-build-$NEW
    [ -d "$B" ] || git worktree add -q --detach "$B" "$NEW"
    note=""
    if ! grep -q '"mibz2-inmem"' "$B/examples/ab.rs"; then
      git -C "$B" checkout -q "$NEW" -- examples/ab.rs
      git show "$harness:examples/ab.rs" > "$B/examples/ab.rs"
      note=" Its harness is examples/ab.rs at $harness: $NEW_LABEL's own ab predates the in-memory arms."
      echo "bench-release-in-memory: $NEW_LABEL's ab has no in-memory arms; harness from $harness"
    fi
    grep -q 'fn parallel_in_memory' "$B/src/read.rs" || { echo "bench-release-in-memory: $NEW has no BzReader::parallel_in_memory (before 0.5.27)"; exit 1; }
    (cd "$B" && cargo build -q --release --example ab --example windows)
    AB=$B/target/release/examples/ab
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    [ -f "$W/wikidata.bz2" ] || python3 bench/wikidata.py build bench/wikidata.json "$dir" "$B/target/release/examples/windows" "$W/wikidata.bz2"
    [ -f "$W/wikidata-x4.bz2" ] || cat "$W/wikidata.bz2" "$W/wikidata.bz2" "$W/wikidata.bz2" "$W/wikidata.bz2" > "$W/wikidata-x4.bz2"
    threads="{{THREADS}}"
    [ -n "$threads" ] || threads=$(python3 -c "import os; n = os.cpu_count(); print(','.join(map(str, sorted(t for t in {1, 2, 4, 8, 10, 12, 16, n // 2, n} if t <= n))))")
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads "$threads")
    python3 bench/settle_policy.py describe --driver "$AB" --family pinned --threads "$threads"
    "$AB" run "$O/runs.jsonl" --arms "mibz2-inmem,mibz2-inmem-lent,mibz2-mem,mibz2-mem-lent" \
      --threads "$threads" --rounds {{ROUNDS}} --spread "${settle[@]}" "$W/wikidata.bz2" "$W/wikidata-x4.bz2"
    "$AB" summary "$O/runs.jsonl" --ref mibz2-mem | tee "$O/summary.txt"
    python3 bench/in_memory.py record "$O/recorded-tmp" --runs "$O/runs.jsonl" --env "$O/env.json" \
      --lscpu "$O/lscpu.txt" --release "$NEW_LABEL" \
      --file "wikidata=$W/wikidata.bz2" --file "wikidata-x4=$W/wikidata-x4.bz2" \
      --note "One release build ($NEW_LABEL), its harness's in-memory arms paired round by round: each time is the reader's own span, building it over input already in memory and delivering every byte (ab's last_byte_s - read_s), every byte hashed as it is delivered.$note"
    mv "$O/recorded-tmp/$(ls "$O/recorded-tmp")" "$O/recorded" && rmdir "$O/recorded-tmp"
    bash bench/bundle.sh "$O"

# The Cells induction elision (#408) against its merge base on this machine, at the thread
# counts where the shipped decoder uses Cells (below 6 physical cores) and two above as a
# no-change check (#145 LOG on the queue entry). The release-scaling recipe, pinned to two commits.
bench-elision-scaling:
    git fetch -q origin perf/cells-elision
    just bench-release-scaling 2bb8e5d406fa57efe78c992349523ca0e25f5e85 55a58b18b1a40d7ee0ba01ea47a48bf60f8ce2ca 10 "1,2,3,4,5,6,8"

# Team size against live tables (docs/journal/2026-11-06-team-size.md, registered before any
# run): what holds the decoder at its 8-thread ceiling. The cooperative decoder at teams × k
# with the default's window (mibz2-team2/3/4 at T threads run T // k teams of k; mibz2, the
# policy, runs 4 × 2 on the i9 from 8 threads up) at 8, 10, 12 and 16 threads, paired by
# round against mibz2 at 8; then perf's counters on the registered cells; then the
# occupancy trace of 4 × 2, 4 × 3 and 4 × 4, pinned spread against packed. Writes
# target/team-size/ and prints the report. About 20 minutes. Close the browser and anything
# busy first.
#   just bench-team-size
#   just bench-team-size 20 "8,10,12,16" /path/to/big.bz2
# It keeps its own console log and ends by packing the attempt into one .tar.gz to upload.

# Teams of 2, 3 and 4 at fixed live tables, against today's 4 × 2
bench-team-size ROUNDS="20" THREADS="8,10,12,16" *FILES="":
    #!/usr/bin/env bash
    set -euo pipefail
    # each attempt in a directory of its own, never overwritten: the registration's
    # invalidation and confirmation rules need every attempt's evidence
    B=$PWD/target/team-size
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-team-size: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    cargo build -q --release --example ab --example windows
    cargo build -q --release --features trace --example occupancy
    AB=$PWD/target/release/examples/ab
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" target/release/examples/windows "$B/wikidata.bz2"
    ln -sf "$B/wikidata.bz2" "$W/wikidata.bz2"
    "$AB" env > "$W/env.json"
    lscpu > "$W/lscpu.txt"
    git rev-parse HEAD > "$W/commit.txt"
    "$AB" run "$W/runs.jsonl" --arms "mibz2,mibz2-team2,mibz2-team3,mibz2-team4" \
      --threads "{{THREADS}}" --rounds {{ROUNDS}} "$W/wikidata.bz2" {{FILES}}
    cells="mibz2@8,mibz2-team3@12,mibz2-team4@16,mibz2-team2@10,mibz2-team2@12,mibz2-team3@10"
    if perf stat -e cycles -- true >/dev/null 2>&1; then
      python3 bench/team_size.py counters "$AB" "$W/wikidata.bz2" "$W/counters.jsonl" --cells "$cells" \
        || echo "bench-team-size: the counters failed; the timed report stands without them"
    else
      echo "bench-team-size: perf can't count here (try: sudo sysctl kernel.perf_event_paranoid=1); no counters"
    fi
    ctr=(); [ -s "$W/counters.jsonl" ] && ctr=(--counters "$W/counters.jsonl")
    python3 bench/team_size.py report "$W/runs.jsonl" "${ctr[@]}" --ref mibz2@8 --rounds {{ROUNDS}} \
      --arms "mibz2,mibz2-team2,mibz2-team3,mibz2-team4" --threads "{{THREADS}}" --out "$W/team-size"
    for tk in 8:2 12:3 16:4; do
      t=${tk%:*}; k=${tk#*:}
      target/release/examples/occupancy "$W/wikidata.bz2" --threads "$t" --teams "$k" \
        --placements spread/packed --rounds 6 --out "$W/occupancy-t${t}-k${k}.json" \
        --meta "commit=$(git rev-parse HEAD)" \
        || echo "bench-team-size: the occupancy pass at $t threads, teams of $k, failed"
    done
    bash bench/bundle.sh "$W"

# The three-team policy's workstation A/B (docs/journal/2026-11-06-three-team-policy.md,
# registered before any run): this commit's default plan against its merge base's, at the
# same requested thread counts, 20 paired rounds on the bench's Wikidata sample, judged by
# bench/policy_ab.py under the rule Louis approved. The run and its confirmation are two runs
# of this same recipe at the same commit. About 10 minutes; it ends with one .tar.gz to upload.
#   just bench-three-team-policy

# Head default against base default, 8 to 20 threads
bench-three-team-policy:
    #!/usr/bin/env bash
    set -euo pipefail
    # each attempt in a directory of its own, never overwritten
    B=$PWD/target/three-team-policy
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-three-team-policy: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    # every attempt ends with one stated outcome (outcome.txt) and is packed, however it ends:
    # a refusal, a failed build, a broken report or a full run
    outcome="INCOMPLETE: stopped before the run finished (see console.log)"
    finish() {
      status=$?
      echo "$outcome" > "$W/outcome.txt"
      echo "bench-three-team-policy: OUTCOME: $outcome"
      bash bench/bundle.sh "$W"
      # (VALID PASS and VALID FAIL exit 0, INVALID 1, anything that kept the run from a
      # verdict, a refusal or a report error among them, 2 or its own failing status)
      case "$outcome" in
        "VALID "*) exit 0 ;;
        INVALID*) exit 1 ;;
        *) [ "$status" -ne 0 ] && exit "$status"; exit 2 ;;
      esac
    }
    trap finish EXIT
    fail() { outcome="REFUSED: $*"; echo "bench-three-team-policy: $*"; exit 1; }
    # the commits the registration froze (bench/three-team-policy.frozen): the candidate, whose
    # build and workload inputs HEAD must match exactly, and the base it is measured against
    frozen=bench/three-team-policy.frozen
    cand=$(awk '$1 == "candidate" {print $2}' "$frozen")
    base=$(awk '$1 == "base" {print $2}' "$frozen")
    [[ $cand =~ ^[0-9a-f]{40}$ && $base =~ ^[0-9a-f]{40}$ ]] || fail "$frozen names no frozen candidate and base yet; nothing to run"
    # what the builds and the workload are made from: sources, Cargo's files and configuration,
    # the harness, the corpus's builder and manifest, the judge and this recipe
    # (a path that doesn't exist counts too: one appearing, such as a build.rs or a toolchain
    # file, is a change)
    measured=(src Cargo.toml Cargo.lock .cargo build.rs rust-toolchain rust-toolchain.toml examples bench/policy_ab.py bench/wikidata.json bench/wikidata.py .just/bench.just)
    # no environment that changes how Cargo, rustc or rustup build, or how ab observes: any
    # CARGO_* or RUST* variable but those that only say where they are installed, how Cargo
    # reaches its registry (the lockfile pins what it fetches) or how it prints, and the
    # census's interval, which stays at its registered 5 ms
    overrides=$(env | cut -d= -f1 | grep -E '^(CARGO_|RUST|AB_CENSUS_MS$|AB_SAMPLE_MS$)' | grep -vxE 'CARGO_HOME|RUSTUP_HOME|RUST_BACKTRACE|RUST_LOG|CARGO_(HTTP|NET|TERM)_[A-Z_]+' || true)
    [ -z "$overrides" ] || fail "unset these, so both builds and both arms run the same, registered way: $(echo $overrides)"
    [ -z "$(git status --porcelain --untracked-files=no)" ] || fail "the checkout has uncommitted changes"
    [ -z "$(git status --porcelain --untracked-files=all -- "${measured[@]}")" ] || fail "untracked files among the build and workload inputs"
    git cat-file -e "$cand^{commit}" && git cat-file -e "$base^{commit}" || fail "fetch the branch: the frozen commits are missing"
    git diff --quiet "$cand" HEAD -- "${measured[@]}" || fail "HEAD's build or workload inputs differ from the frozen candidate $cand"
    head=$(git rev-parse HEAD)
    echo "head $head (build and workload inputs as candidate $cand)"; echo "base $base"
    printf 'head %s\ncandidate %s\nbase %s\n' "$head" "$cand" "$base" > "$W/commits.txt"
    [ -d "$B/build-$base" ] || git worktree add -q --detach "$B/build-$base" "$base"
    [ "$(git -C "$B/build-$base" rev-parse HEAD)" = "$base" ] || fail "$B/build-$base is not at the base $base"
    [ -z "$(git -C "$B/build-$base" status --porcelain --untracked-files=all)" ] || fail "$B/build-$base has changes or untracked files"
    # (each executable as Cargo reports building it, from its own checkout, then copied into
    # this attempt's directory: the copies are what run and what the digests describe, so
    # neither build can overwrite the other's, wherever Cargo's target directory is)
    built() {  # built DIR EXAMPLE...: build in DIR, print each example's executable, in order
      local dir=$1; shift
      local args=(); for e in "$@"; do args+=(--example "$e"); done
      (cd "$dir" && cargo build -q --release --message-format=json-render-diagnostics "${args[@]}") \
        | python3 -c 'import json,sys
    want=sys.argv[1:]; got={}
    for line in sys.stdin:
        m=json.loads(line)
        if m.get("reason")=="compiler-artifact" and m.get("executable") and m["target"]["name"] in want and "example" in m["target"]["kind"]:
            got[m["target"]["name"]]=m["executable"]
    missing=[w for w in want if w not in got]
    if missing: sys.exit("no executable reported for: "+" ".join(missing))
    print("\n".join(got[w] for w in want))' "$@"
    }
    # Cargo reads `.cargo/config(.toml)` in every directory above where it builds. The base
    # checkout sits inside this one, so a configuration between the two (in target/, or this
    # checkout's own root) would reach the base build only: refused. Above this checkout both
    # builds read the same files, which inputs.txt records
    configs() { local d=$1 stop=$2; while :; do for f in "$d/.cargo/config" "$d/.cargo/config.toml"; do [ -f "$f" ] && echo "$f"; done; [ "$d" = "$stop" ] && break; d=$(dirname "$d"); done; return 0; }
    only_base=$(configs "$(dirname "$B/build-$base")" "$PWD")
    [ -z "$only_base" ] || fail "Cargo configuration only the base build would read: $(echo $only_base)"
    # the toolchain each build will use, asked in its own checkout (a toolchain file there
    # would change it): they must be the same
    tool() { (cd "$1" && rustc -vV && cargo -V); }
    [ "$(tool "$PWD")" = "$(tool "$B/build-$base")" ] || fail "the two checkouts select different toolchains"
    mkdir "$W/bin"
    # (one build at a time, its status checked here, and its executable copied before the
    # next build starts: a target directory both share can't swap one build's for the other's)
    base_built=$(built "$B/build-$base" ab) || fail "the base build failed"
    cp "$base_built" "$W/bin/ab-base"
    sha256sum "$W/bin/ab-base" > "$W/bin/ab-base.sha256"
    head_built=$(built "$PWD" ab windows) || fail "the head build failed"
    [ "$(printf '%s\n' "$head_built" | wc -l)" = 2 ] || fail "Cargo reported no executables for the head build"
    cp "$(printf '%s\n' "$head_built" | sed -n 1p)" "$W/bin/ab-head"
    cp "$(printf '%s\n' "$head_built" | sed -n 2p)" "$W/bin/windows"
    sha256sum -c --quiet "$W/bin/ab-base.sha256" || fail "the base executable changed after it was copied"
    AB=$W/bin/ab-head
    BASEAB=$W/bin/ab-base
    WINDOWS=$W/bin/windows
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$WINDOWS" "$B/wikidata.bz2"
    ln -sf "$B/wikidata.bz2" "$W/wikidata.bz2"
    # what ran: both executables, the corpus and the toolchain, by digest, and the Cargo
    # configuration outside the repository, which applies to both builds alike
    {
      sha256sum "$AB" "$BASEAB" "$WINDOWS" "$B/wikidata.bz2"
      tool "$PWD"
      # (one path a line, so a directory with a space in its name stays one path)
      { printf '%s\n' "${CARGO_HOME:-$HOME/.cargo}/config" "${CARGO_HOME:-$HOME/.cargo}/config.toml"; configs "$(dirname "$PWD")" /; } \
        | while IFS= read -r f; do [ -f "$f" ] && sha256sum "$f"; done; true
      echo "census every 5 ms (AB_CENSUS_MS unset)"
    } > "$W/inputs.txt"
    cat "$W/inputs.txt"
    "$AB" env > "$W/env.json"
    lscpu > "$W/lscpu.txt"
    "$AB" run "$W/runs.jsonl" --arms "mibz2,mibz2@$BASEAB" \
      --threads "8,9,10,11,12,16,20" --rounds 20 "$W/wikidata.bz2"
    # the verdict: VALID PASS, VALID FAIL or INVALID, from the report's own fields; a report
    # that couldn't be written is said to be so, and points to nothing
    set +e
    python3 bench/policy_ab.py report "$W/runs.jsonl" --out "$W/policy-ab"
    rc=$?
    set -e
    if [ "$rc" -le 1 ] && [ -s "$W/policy-ab.json" ] && [ -s "$W/policy-ab.md" ]; then
      outcome=$(python3 -c 'import json,sys; v=json.load(open(sys.argv[1])); print(("VALID PASS" if v["pass"] else "VALID FAIL") if v["valid"] else "INVALID: " + "; ".join(v["problems"]))' "$W/policy-ab.json")
    else
      outcome="REPORT ERROR: policy_ab.py exited $rc without writing its report"
    fi

# The pipelined team on the workstation (docs/journal/2026-11-07-team-pipeline-registration.md,
# registered before any run): 3 × 3 and 3 × 4, each pipelined (mibz2-pipe3/4, research,
# opt-in) and not (mibz2-team3/4), with the default (mibz2) as the product reference, at 10
# and 12 threads, interleaved by round; then occupancy traces of each registered plan with the
# pipeline's phase marks; then bench/team_pipeline.py's report and verdict. About 25 minutes.
# Close the browser and anything busy first.
#   just submit bench-team-pipeline
# DRY=1 is the untimed check of the recipe itself (one round, one trace round, no settling):
# never evidence, and the report never calls it VALID. CORPUS= a .bz2 to use instead of
# building the bench's sample.

# Pipelined teams against their non-pipelined twins, at 3 × 3 and 3 × 4
bench-team-pipeline ROUNDS="20" DRY="" CORPUS="":
    #!/usr/bin/env bash
    set -euo pipefail
    # each attempt in a directory of its own, never overwritten
    B=$PWD/target/team-pipeline
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-team-pipeline: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    # every attempt ends with one stated outcome (outcome.txt) and is packed, however it ends:
    # a refusal, a failed build, a broken report or a full run
    outcome="INCOMPLETE: stopped before the run finished (see console.log)"
    finish() {
      status=$?
      echo "$outcome" > "$W/outcome.txt"
      echo "bench-team-pipeline: OUTCOME: $outcome"
      bash bench/bundle.sh "$W"
      case "$outcome" in
        VALID*) exit 0 ;;
        INVALID*) exit 1 ;;
        *) [ "$status" -ne 0 ] && exit "$status"; exit 2 ;;
      esac
    }
    trap finish EXIT
    fail() { outcome="REFUSED: $*"; echo "bench-team-pipeline: $*"; exit 1; }
    rounds={{ROUNDS}}; trace_rounds=6; busy=(); dry="{{DRY}}"
    if [ -n "$dry" ]; then
      rounds=1; trace_rounds=1; busy=(--max-busy 64 --settle 0.2)
      echo "bench-team-pipeline: DRY RUN: one round, untimed; not evidence" | tee "$W/DRY-RUN.txt"
    fi
    git rev-parse HEAD > "$W/commit.txt"
    git status --porcelain --untracked-files=no > "$W/git-status.txt"
    # the registration's frozen commit (bench/team-pipeline.frozen): everything the run is
    # built, driven and judged from must be as it was there
    frozen=$(awk '$1 == "frozen" {print $2}' bench/team-pipeline.frozen)
    [[ $frozen =~ ^[0-9a-f]{40}$ ]] || fail "bench/team-pipeline.frozen names no frozen commit"
    measured=(src Cargo.toml Cargo.lock .cargo build.rs rust-toolchain rust-toolchain.toml examples
      bench/team_pipeline.py bench/team_size.py bench/wikidata.py bench/wikidata.json bench/bundle.sh
      .just/bench.just docs/journal/2026-11-07-team-pipeline-registration.md)
    [ ! -s "$W/git-status.txt" ] || fail "the checkout has uncommitted changes"
    [ -z "$(git status --porcelain --untracked-files=all -- "${measured[@]}")" ] || fail "untracked files among the measured inputs"
    git cat-file -e "$frozen^{commit}" || fail "fetch the branch: the frozen commit $frozen is missing"
    if ! git diff --quiet "$frozen" HEAD -- "${measured[@]}"; then
      echo "the measured inputs differ from the frozen $frozen" > "$W/NOT-FROZEN.txt"
      fail "HEAD's measured inputs differ from the frozen $frozen"
    fi
    echo "frozen $frozen" > "$W/frozen.txt"
    cargo build -q --release --example ab --example windows
    cargo build -q --release --features trace --example occupancy
    AB=$PWD/target/release/examples/ab
    corpus="{{CORPUS}}"
    if [ -z "$corpus" ]; then
      dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
      if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
        git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
          && git archive origin/bench-data "$dir" | tar -x || true
      fi
      python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
      python3 bench/wikidata.py build bench/wikidata.json "$dir" target/release/examples/windows "$B/wikidata.bz2"
      corpus=$B/wikidata.bz2
    fi
    ln -sf "$(realpath "$corpus")" "$W/wikidata.bz2"
    sha256sum "$corpus" > "$W/corpus.sha256"
    "$AB" env > "$W/env.json"
    lscpu > "$W/lscpu.txt"
    arms="mibz2,mibz2-team3,mibz2-pipe3,mibz2-team4,mibz2-pipe4"
    "$AB" run "$W/runs.jsonl" --arms "$arms" --threads 10,12 --rounds "$rounds" "${busy[@]}" "$W/wikidata.bz2"
    "$AB" summary "$W/runs.jsonl" --ref mibz2 > "$W/summary.txt" || true
    occ=()
    for tkm in 10:3:teams 10:3:pipe 12:4:teams 12:4:pipe; do
      IFS=: read -r t k m <<< "$tkm"
      o="$W/occupancy-t$t-$m$k.json"
      if target/release/examples/occupancy "$W/wikidata.bz2" --threads "$t" "--$m" "$k" \
          --rounds "$trace_rounds" --out "$o" --meta "commit=$(git rev-parse HEAD)" \
          > "$W/occupancy-t$t-$m$k.txt" 2>&1; then
        occ+=("$o")
      else
        echo "bench-team-pipeline: the occupancy pass at $t threads, $m of $k, failed"
      fi
    done
    status=0
    python3 bench/team_pipeline.py report "$W/runs.jsonl" --occupancy "${occ[@]}" \
      --out "$W/team-pipeline" || status=$?
    verdict=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["verdict"])' "$W/team-pipeline.json" 2>/dev/null || echo "")
    case "$verdict" in
      VALID) outcome="VALID: see team-pipeline.md for the registered comparisons' outcomes" ;;
      INVALID) outcome="INVALID: see team-pipeline.md's validity checks" ;;
      *) outcome="REPORT FAILED (status $status): see console.log" ;;
    esac

# The machine-state recorder's own check on the workstation (bench 3.4.0;
# docs/journal/2026-11-09-telemetry-check-registration.md, registered and frozen before use):
# `ab telemetry-check`'s cases, with `ab env`, three `ab sample` readings and lscpu, as one
# bundle. It times no decoder and is no performance evidence; it uses CPU-time budgets and
# counters only to exercise the recorder. Read-only: it changes no setting. Run once; no retry.
# Its exit: 0 CHECKED (no case FAILed or was INCOMPLETE), 1 FAILED or REFUSED, 3 INCOMPLETE,
# kept through the bundle and `just submit`. About a minute once built (at most 5 minutes).
#   just submit bench-telemetry-check

# The machine-state recorder's failure paths and coverage, checked once
bench-telemetry-check:
    #!/usr/bin/env bash
    set -euo pipefail
    # each attempt in a directory of its own, never overwritten
    B=$PWD/target/telemetry-check
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-telemetry-check: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    # the outcome decides the exit, whatever the last command's status: a FAIL or an
    # INCOMPLETE check is bundled, and still exits nonzero
    outcome="INCOMPLETE: stopped before the check finished (see console.log)"
    finish() {
      echo "$outcome" > "$W/outcome.txt"
      echo "bench-telemetry-check: OUTCOME: $outcome"
      bash bench/bundle.sh "$W" || { echo "bench-telemetry-check: bundling failed"; exit 2; }
      case "$outcome" in
        CHECKED*) exit 0 ;;
        FAILED*|REFUSED*) exit 1 ;;
        *) exit 3 ;;
      esac
    }
    trap finish EXIT
    fail() { outcome="REFUSED: $*"; echo "bench-telemetry-check: $*"; exit 1; }
    git rev-parse HEAD > "$W/commit.txt"
    printf 'head %s\n' "$(cat "$W/commit.txt")" > "$W/commits.txt"
    git status --porcelain --untracked-files=no > "$W/git-status.txt"
    # the registration's frozen commit (bench/telemetry-check.frozen): what the check is built
    # and driven from must be as it was there, and committed
    frozen=$(awk '$1 == "frozen" {print $2}' bench/telemetry-check.frozen)
    [[ $frozen =~ ^[0-9a-f]{40}$ ]] || fail "bench/telemetry-check.frozen names no frozen commit"
    measured=(src Cargo.toml Cargo.lock .cargo build.rs rust-toolchain rust-toolchain.toml examples
      tests/common bench/bundle.sh .just/bench.just
      docs/journal/2026-11-09-telemetry-check-registration.md)
    [ ! -s "$W/git-status.txt" ] || fail "the checkout has uncommitted changes"
    [ -z "$(git status --porcelain --untracked-files=all -- "${measured[@]}")" ] || fail "untracked files among the measured inputs"
    git cat-file -e "$frozen^{commit}" || fail "fetch the branch: the frozen commit $frozen is missing"
    if ! git diff --quiet "$frozen" HEAD -- "${measured[@]}"; then
      echo "the measured inputs differ from the frozen $frozen" > "$W/NOT-FROZEN.txt"
      fail "HEAD's measured inputs differ from the frozen $frozen"
    fi
    echo "frozen $frozen" > "$W/frozen.txt"
    # the executable Cargo reports building, wherever its target directory is: never an
    # older one at a guessed path
    AB=$(cargo build -q --release --example ab --message-format=json-render-diagnostics \
      | python3 -c 'import json, sys
    got = [m["executable"] for m in map(json.loads, sys.stdin) if m.get("reason") == "compiler-artifact" and m.get("executable") and m["target"]["name"] == "ab" and "example" in m["target"]["kind"]]
    sys.exit("cargo reported no ab executable") if len(got) != 1 else print(got[0])') \
      || fail "the build reported no ab executable"
    [ -x "$AB" ] || fail "cargo's reported $AB is not an executable"
    { echo "executable $AB"; rustc -vV; cargo -V; } > "$W/build.txt"
    sha256sum "$AB" | sed "s|$AB|ab|" > "$W/inputs.txt"
    "$AB" env > "$W/env.json"
    lscpu > "$W/lscpu.txt"
    "$AB" sample --count 3 --interval 1 > "$W/sample.jsonl"
    # once, bounded: each case by its own deadline, the whole check by 300 s
    status=0
    timeout 300 "$AB" telemetry-check > "$W/telemetry-check.jsonl" || status=$?
    [ "$(sha256sum "$AB" | cut -d' ' -f1)" = "$(cut -d' ' -f1 "$W/inputs.txt")" ] \
      || { outcome="INCOMPLETE: the executable changed while the check ran"; exit 3; }
    python3 -c 'import json, sys
    for l in open(sys.argv[1]):
        r = json.loads(l)
        print(r["status"].ljust(12), r["case"].ljust(36), r["detail"])' "$W/telemetry-check.jsonl" | tee "$W/telemetry-check.txt" || true
    counts=$(python3 -c 'import collections, json, sys
    c = collections.Counter(json.loads(l)["status"] for l in open(sys.argv[1]))
    print(", ".join(f"{k} {v}" for k, v in sorted(c.items())))' "$W/telemetry-check.jsonl" 2>/dev/null || echo "unreadable")
    case "$status" in
      0) outcome="CHECKED: no case FAILed or INCOMPLETE ($counts); see telemetry-check.txt" ;;
      1) outcome="FAILED: a case FAILed ($counts); see telemetry-check.txt" ;;
      3) outcome="INCOMPLETE: a case could not finish validly ($counts); see telemetry-check.txt" ;;
      124) outcome="INCOMPLETE: the check passed its 300 s bound ($counts)" ;;
      *) outcome="INCOMPLETE: the check exited $status ($counts); see console.log" ;;
    esac

# The pipelined team's two levers on the workstation
# (docs/journal/2026-11-07-pipeline-levers-registration.md, registered before any run): at
# 3 × 3 on 10 threads and 3 × 4 on 12, the registered pipe (mibz2-pipe3/4) against each lever
# alone (-park, -small), the spin-budget control (-spin2k), and park and small together
# (-both), with the non-pipelined twins (mibz2-team3/4) and the default (mibz2, the noise
# control's reference at 10); each thread count its own ab run, interleaved by round; then
# occupancy traces of every pipelined arm with the phase marks; then bench/pipeline_levers.py's
# report and verdict. About 40 minutes. Close the browser and anything busy first.
#   just submit bench-pipeline-levers
# DRY=1 is the untimed check of the recipe itself (one round, one trace round, no settling):
# DRY=validate checks every planned ab invocation before opening a corpus or timing.
# Neither dry mode is evidence. CORPUS= a .bz2 to use instead of
# building the bench's sample.

# The pipelined team's levers (park, spin2k, small blocks, both) against the registered pipe
bench-pipeline-levers ROUNDS="20" DRY="" CORPUS="":
    #!/usr/bin/env bash
    set -euo pipefail
    rounds={{ROUNDS}}; trace_rounds=6; busy=(); dry="{{DRY}}"
    if [ -n "$dry" ] && [ "$dry" != validate ]; then
      rounds=1; trace_rounds=1; busy=(--max-busy 64 --settle 0.2)
    fi
    build_ab() {
      cargo build -q --locked --release --example ab --message-format=json-render-diagnostics \
        | python3 -c 'import json, sys
    paths = [m["executable"] for m in map(json.loads, sys.stdin)
             if m.get("reason") == "compiler-artifact" and m["target"]["name"] == "ab"
             and "example" in m["target"]["kind"] and m.get("executable")]
    sys.exit("expected one executable for ab") if len(paths) != 1 else print(paths[0])'
    }
    # Both passes use the same arguments and binary. Validate the entire grid before
    # starting even its first cell.
    grid() {
      for tk in 10:3 12:4; do
        local t k arms
        IFS=: read -r t k <<< "$tk"
        if [ "$t" = 10 ]; then arms="mibz2,mibz2-team3"; else arms="mibz2-team4"; fi
        arms="$arms,mibz2-pipe$k,mibz2-pipe$k-spin2k,mibz2-pipe$k-park,mibz2-pipe$k-small,mibz2-pipe$k-both"
        "$AB" "$@" run "$W/runs.jsonl" --arms "$arms" --threads "$t" --rounds "$rounds" "${busy[@]}" "$W/wikidata.bz2" || return
      done
    }
    if [ "$dry" = validate ]; then
      AB=$(build_ab)
      W=$PWD/target/pipeline-levers/validation
      grid validate
      exit 0
    fi
    # each attempt in a directory of its own, never overwritten
    B=$PWD/target/pipeline-levers
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-pipeline-levers: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    # every attempt ends with one stated outcome (outcome.txt) and is packed, however it ends:
    # a refusal, a failed build, a broken report or a full run
    outcome="INCOMPLETE: stopped before the run finished (see console.log)"
    finish() {
      status=$?
      echo "$outcome" > "$W/outcome.txt"
      echo "bench-pipeline-levers: OUTCOME: $outcome"
      bash bench/bundle.sh "$W"
      case "$outcome" in
        VALID*) exit 0 ;;
        INVALID*) exit 1 ;;
        *) [ "$status" -ne 0 ] && exit "$status"; exit 2 ;;
      esac
    }
    trap finish EXIT
    fail() { outcome="REFUSED: $*"; echo "bench-pipeline-levers: $*"; exit 1; }
    if [ -n "$dry" ]; then
      echo "bench-pipeline-levers: DRY RUN: one round, untimed; not evidence" | tee "$W/DRY-RUN.txt"
    fi
    git rev-parse HEAD > "$W/commit.txt"
    git status --porcelain --untracked-files=no > "$W/git-status.txt"
    # the registration's frozen commit (bench/pipeline-levers.frozen): everything the run is
    # built, driven and judged from must be as it was there
    frozen=$(awk '$1 == "frozen" {print $2}' bench/pipeline-levers.frozen)
    [[ $frozen =~ ^[0-9a-f]{40}$ ]] || fail "bench/pipeline-levers.frozen names no frozen commit"
    measured=(src Cargo.toml Cargo.lock .cargo build.rs rust-toolchain rust-toolchain.toml examples
      bench/pipeline_levers.py bench/team_size.py bench/wikidata.py bench/wikidata.json bench/bundle.sh
      .just/bench.just docs/journal/2026-11-07-pipeline-levers-registration.md)
    [ ! -s "$W/git-status.txt" ] || fail "the checkout has uncommitted changes"
    [ -z "$(git status --porcelain --untracked-files=all -- "${measured[@]}")" ] || fail "untracked files among the measured inputs"
    git cat-file -e "$frozen^{commit}" || fail "fetch the branch: the frozen commit $frozen is missing"
    if ! git diff --quiet "$frozen" HEAD -- "${measured[@]}"; then
      echo "the measured inputs differ from the frozen $frozen" > "$W/NOT-FROZEN.txt"
      fail "HEAD's measured inputs differ from the frozen $frozen"
    fi
    echo "frozen $frozen" > "$W/frozen.txt"
    AB=$(build_ab)
    grid validate || fail "the compiled harness refused a planned configuration"
    cargo build -q --release --example windows
    cargo build -q --release --features trace --example occupancy
    corpus="{{CORPUS}}"
    if [ -z "$corpus" ]; then
      dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
      if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
        git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
          && git archive origin/bench-data "$dir" | tar -x || true
      fi
      python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
      python3 bench/wikidata.py build bench/wikidata.json "$dir" target/release/examples/windows "$B/wikidata.bz2"
      corpus=$B/wikidata.bz2
    fi
    ln -sf "$(realpath "$corpus")" "$W/wikidata.bz2"
    sha256sum "$corpus" > "$W/corpus.sha256"
    "$AB" env > "$W/env.json"
    lscpu > "$W/lscpu.txt"
    grid
    "$AB" summary "$W/runs.jsonl" --ref mibz2-pipe3 > "$W/summary.txt" || true
    occ=()
    for tkl in 10:3: 10:3:spin2k 10:3:park 10:3:small 10:3:both 12:4: 12:4:spin2k 12:4:park 12:4:small 12:4:both; do
      IFS=: read -r t k l <<< "$tkl"
      lever=(); name="occupancy-t$t-pipe$k"
      if [ -n "$l" ]; then lever=(--levers "$l"); name="$name-$l"; fi
      o="$W/$name.json"
      if target/release/examples/occupancy "$W/wikidata.bz2" --threads "$t" --pipe "$k" "${lever[@]}" \
          --rounds "$trace_rounds" --out "$o" --meta "commit=$(git rev-parse HEAD)" \
          > "$W/$name.txt" 2>&1; then
        occ+=("$o")
      else
        echo "bench-pipeline-levers: the occupancy pass at $t threads, pipe $k ${l:-(no lever)}, failed"
      fi
    done
    status=0
    python3 bench/pipeline_levers.py report "$W/runs.jsonl" --occupancy "${occ[@]}" \
      --out "$W/pipeline-levers" || status=$?
    verdict=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["verdict"])' "$W/pipeline-levers.json" 2>/dev/null || echo "")
    case "$verdict" in
      VALID) outcome="VALID: see pipeline-levers.md for the registered comparisons' outcomes" ;;
      INVALID) outcome="INVALID: see pipeline-levers.md's validity checks" ;;
      *) outcome="REPORT FAILED (status $status): see console.log" ;;
    esac

# Test CI discovers validate-<recipe> entries. The check covers the recipe's
# default arguments, so a plan whose arguments change its arms needs its own entry.
validate-bench-pipeline-levers:
    just bench-pipeline-levers 20 validate

# The pipelined default's workstation A/B (docs/journal/2026-11-07-pipelined-default-registration.md,
# registered before any run): this commit's default decoder (pipelined teams with park and
# small at three teams of three) against v0.2.5's (plain teams), pinned by the release
# commit's SHA, at the same requested thread counts, 20 paired rounds on the bench's Wikidata
# sample, judged by bench/pipelined_default.py. One run, as decided. About 10 minutes; it ends
# with one .tar.gz.
#   just submit bench-pipelined-default
# A DRY value is the untimed check of the recipe itself (one round, no settling), with
# optionally a CORPUS, a .bz2 to use instead of building the bench's sample, both positional:
#   just bench-pipelined-default 1 [CORPUS]
# never evidence, and the report never calls it VALID.

# Head default (pipelined at 3 × 3) against v0.2.5's default, 8 to 20 threads
bench-pipelined-default DRY="" CORPUS="":
    #!/usr/bin/env bash
    set -euo pipefail
    # each attempt in a directory of its own, never overwritten
    B=$PWD/target/pipelined-default
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-pipelined-default: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    # every attempt ends with one stated outcome (outcome.txt) and is packed, however it ends:
    # a refusal, a failed build, a broken report or a full run
    outcome="INCOMPLETE: stopped before the run finished (see console.log)"
    finish() {
      status=$?
      echo "$outcome" > "$W/outcome.txt"
      echo "bench-pipelined-default: OUTCOME: $outcome"
      bash bench/bundle.sh "$W"
      # (VALID PASS and VALID FAIL exit 0, INVALID 1, anything that kept the run from a
      # verdict, a refusal or a report error among them, 2 or its own failing status)
      case "$outcome" in
        "VALID "*) exit 0 ;;
        INVALID*) exit 1 ;;
        *) [ "$status" -ne 0 ] && exit "$status"; exit 2 ;;
      esac
    }
    trap finish EXIT
    fail() { outcome="REFUSED: $*"; echo "bench-pipelined-default: $*"; exit 1; }
    rounds=20; busy=(); dry="{{DRY}}"; corpus="{{CORPUS}}"
    if [ -n "$dry" ]; then
      rounds=1; busy=(--max-busy 64 --settle 0.2)
      echo "bench-pipelined-default: DRY RUN: one round, untimed; not evidence" | tee "$W/DRY-RUN.txt"
    elif [ -n "$corpus" ]; then
      fail "a CORPUS is for a DRY check only; the registered run builds the bench's sample"
    fi
    # the commits the registration froze (bench/pipelined-default.frozen): the candidate, whose
    # build and workload inputs HEAD must match exactly, and the base it is measured against
    frozen=bench/pipelined-default.frozen
    cand=$(awk '$1 == "candidate" {print $2}' "$frozen")
    base=$(awk '$1 == "base" {print $2}' "$frozen")
    [[ $cand =~ ^[0-9a-f]{40}$ && $base =~ ^[0-9a-f]{40}$ ]] || fail "$frozen names no frozen candidate and base yet; nothing to run"
    # (the base is v0.2.5's release commit, by its SHA, never by the tag's name)
    [ "$base" = e46f826379313b7a04d93005c349e2aada203582 ] || fail "$frozen's base $base is not v0.2.5's release commit e46f8263"
    # what the builds and the workload are made from: sources, Cargo's files and configuration,
    # the harness, the corpus's builder and manifest, the judge and this recipe
    # (a path that doesn't exist counts too: one appearing, such as a build.rs or a toolchain
    # file, is a change)
    measured=(src Cargo.toml Cargo.lock .cargo build.rs rust-toolchain rust-toolchain.toml examples bench/pipelined_default.py bench/wikidata.json bench/wikidata.py bench/bundle.sh .just/bench.just
      docs/journal/2026-11-07-pipelined-default-registration.md)
    # no environment that changes how Cargo, rustc or rustup build, or how ab observes: any
    # CARGO_* or RUST* variable but those that only say where they are installed, how Cargo
    # reaches its registry (the lockfile pins what it fetches) or how it prints, and the
    # census's interval, which stays at its registered 5 ms
    overrides=$(env | cut -d= -f1 | grep -E '^(CARGO_|RUST|AB_CENSUS_MS$|AB_SAMPLE_MS$)' | grep -vxE 'CARGO_HOME|RUSTUP_HOME|RUST_BACKTRACE|RUST_LOG|CARGO_(HTTP|NET|TERM)_[A-Z_]+' || true)
    [ -z "$overrides" ] || fail "unset these, so both builds and both arms run the same, registered way: $(echo $overrides)"
    [ -z "$(git status --porcelain --untracked-files=no)" ] || fail "the checkout has uncommitted changes"
    [ -z "$(git status --porcelain --untracked-files=all -- "${measured[@]}")" ] || fail "untracked files among the build and workload inputs"
    git cat-file -e "$cand^{commit}" && git cat-file -e "$base^{commit}" || fail "fetch the branch: the frozen commits are missing"
    git diff --quiet "$cand" HEAD -- "${measured[@]}" || fail "HEAD's build or workload inputs differ from the frozen candidate $cand"
    head=$(git rev-parse HEAD)
    echo "head $head (build and workload inputs as candidate $cand)"; echo "base $base"
    printf 'head %s\ncandidate %s\nbase %s\n' "$head" "$cand" "$base" > "$W/commits.txt"
    [ -d "$B/build-$base" ] || git worktree add -q --detach "$B/build-$base" "$base"
    [ "$(git -C "$B/build-$base" rev-parse HEAD)" = "$base" ] || fail "$B/build-$base is not at the base $base"
    [ -z "$(git -C "$B/build-$base" status --porcelain --untracked-files=all)" ] || fail "$B/build-$base has changes or untracked files"
    # (each executable as Cargo reports building it, from its own checkout, then copied into
    # this attempt's directory: the copies are what run and what the digests describe, so
    # neither build can overwrite the other's, wherever Cargo's target directory is)
    built() {  # built DIR EXAMPLE...: build in DIR, print each example's executable, in order
      local dir=$1; shift
      local args=(); for e in "$@"; do args+=(--example "$e"); done
      (cd "$dir" && cargo build -q --release --message-format=json-render-diagnostics "${args[@]}") \
        | python3 -c 'import json,sys
    want=sys.argv[1:]; got={}
    for line in sys.stdin:
        m=json.loads(line)
        if m.get("reason")=="compiler-artifact" and m.get("executable") and m["target"]["name"] in want and "example" in m["target"]["kind"]:
            got[m["target"]["name"]]=m["executable"]
    missing=[w for w in want if w not in got]
    if missing: sys.exit("no executable reported for: "+" ".join(missing))
    print("\n".join(got[w] for w in want))' "$@"
    }
    # Cargo reads `.cargo/config(.toml)` in every directory above where it builds. The base
    # checkout sits inside this one, so a configuration between the two (in target/, or this
    # checkout's own root) would reach the base build only: refused. Above this checkout both
    # builds read the same files, which inputs.txt records
    configs() { local d=$1 stop=$2; while :; do for f in "$d/.cargo/config" "$d/.cargo/config.toml"; do [ -f "$f" ] && echo "$f"; done; [ "$d" = "$stop" ] && break; d=$(dirname "$d"); done; return 0; }
    only_base=$(configs "$(dirname "$B/build-$base")" "$PWD")
    [ -z "$only_base" ] || fail "Cargo configuration only the base build would read: $(echo $only_base)"
    # the toolchain each build will use, asked in its own checkout (a toolchain file there
    # would change it): they must be the same
    tool() { (cd "$1" && rustc -vV && cargo -V); }
    [ "$(tool "$PWD")" = "$(tool "$B/build-$base")" ] || fail "the two checkouts select different toolchains"
    mkdir "$W/bin"
    # (one build at a time, its status checked here, and its executable copied before the
    # next build starts: a target directory both share can't swap one build's for the other's)
    base_built=$(built "$B/build-$base" ab) || fail "the base build failed"
    cp "$base_built" "$W/bin/ab-base"
    sha256sum "$W/bin/ab-base" > "$W/bin/ab-base.sha256"
    head_built=$(built "$PWD" ab windows) || fail "the head build failed"
    [ "$(printf '%s\n' "$head_built" | wc -l)" = 2 ] || fail "Cargo reported no executables for the head build"
    cp "$(printf '%s\n' "$head_built" | sed -n 1p)" "$W/bin/ab-head"
    cp "$(printf '%s\n' "$head_built" | sed -n 2p)" "$W/bin/windows"
    sha256sum -c --quiet "$W/bin/ab-base.sha256" || fail "the base executable changed after it was copied"
    AB=$W/bin/ab-head
    BASEAB=$W/bin/ab-base
    WINDOWS=$W/bin/windows
    if [ -z "$corpus" ]; then
      dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
      if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
        git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
          && git archive origin/bench-data "$dir" | tar -x || true
      fi
      python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
      python3 bench/wikidata.py build bench/wikidata.json "$dir" "$WINDOWS" "$B/wikidata.bz2"
      corpus=$B/wikidata.bz2
    fi
    ln -sf "$(realpath "$corpus")" "$W/wikidata.bz2"
    # what ran: both executables, the corpus and the toolchain, by digest, and the Cargo
    # configuration outside the repository, which applies to both builds alike
    {
      sha256sum "$AB" "$BASEAB" "$WINDOWS" "$(realpath "$corpus")"
      tool "$PWD"
      # (one path a line, so a directory with a space in its name stays one path)
      { printf '%s\n' "${CARGO_HOME:-$HOME/.cargo}/config" "${CARGO_HOME:-$HOME/.cargo}/config.toml"; configs "$(dirname "$PWD")" /; } \
        | while IFS= read -r f; do if [ -f "$f" ]; then sha256sum "$f"; fi; done
      echo "census every 5 ms (AB_CENSUS_MS unset)"
    } > "$W/inputs.txt"
    cat "$W/inputs.txt"
    "$AB" env > "$W/env.json"
    lscpu > "$W/lscpu.txt"
    "$AB" run "$W/runs.jsonl" --arms "mibz2,mibz2@$BASEAB" \
      --threads "8,9,10,11,12,16,20" --rounds "$rounds" "${busy[@]}" "$W/wikidata.bz2"
    # the verdict: VALID PASS, VALID FAIL or INVALID, from the report's own fields; a report
    # that couldn't be written is said to be so, and points to nothing
    set +e
    python3 bench/pipelined_default.py report "$W/runs.jsonl" --out "$W/pipelined-default"
    rc=$?
    set -e
    if [ "$rc" -le 1 ] && [ -s "$W/pipelined-default.json" ] && [ -s "$W/pipelined-default.md" ]; then
      outcome=$(python3 -c 'import json,sys; v=json.load(open(sys.argv[1])); print(("VALID PASS" if v["pass"] else "VALID FAIL") if v["valid"] else "INVALID: " + "; ".join(v["problems"]))' "$W/pipelined-default.json")
    else
      outcome="REPORT ERROR: pipelined_default.py exited $rc without writing its report"
    fi

# The service core's target preflight, alone (docs/journal/2026-11-09-svc-target-registration.md;
# frozen by bench/svc-target.frozen, which names no commit until the Coordinator freezes it):
# examples/svc_target.rs built as Cargo reports it, run once, its record checked whole by
# bench/svc_target_check.py. It times no decoder (no ab grid) and is no performance evidence.
# Read-only. Run once; no retry. Whatever the outcome, the bundle keeps what was reached, and
# `stages.txt` says which stages were reached and which not (an early refusal has no build or
# record, and none is made up). The preflight is sent TERM at 120 s and KILL 10 s later.
# Its exit: 0 TARGET, 4 NOT TARGET, 5 FAILED (a dispatch or decode check failed), 1 REFUSED or
# INVALID RECORD, 3 INCOMPLETE; kept through the bundle and `just submit`. About a minute once
# built.
#   just submit bench-svc-target

# The service core's target predicate and dispatch, read back on this machine, once
bench-svc-target:
    #!/usr/bin/env bash
    set -euo pipefail
    B=$PWD/target/svc-target
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-svc-target: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    outcome="INCOMPLETE: stopped before the preflight finished (see console.log)"
    # the stages, in order, each marked as it completes; stages.txt lists every one, reached
    # or not, with the files that stage leaves
    all_stages=("checks: frozen and clean (frozen.txt)" "build (build.txt, inputs.txt)"
      "raw reads (raw/)" "preflight run (preflight.json, preflight.exit)" "record check (preflight-check.json)")
    reached=0
    mark() { reached=$((reached + 1)); }
    finish() {
      echo "$outcome" > "$W/outcome.txt"
      for i in "${!all_stages[@]}"; do
        if [ "$i" -lt "$reached" ]; then echo "reached: ${all_stages[$i]}"; else echo "not reached: ${all_stages[$i]}"; fi
      done > "$W/stages.txt"
      echo "bench-svc-target: OUTCOME: $outcome"
      bash bench/bundle.sh "$W" || { echo "bench-svc-target: bundling failed"; exit 2; }
      case "$outcome" in
        "TARGET"*) exit 0 ;;
        "NOT TARGET"*) exit 4 ;;
        "FAILED"*) exit 5 ;;
        REFUSED*|"INVALID RECORD"*) exit 1 ;;
        *) exit 3 ;;
      esac
    }
    trap finish EXIT
    fail() { outcome="REFUSED: $*"; echo "bench-svc-target: $*"; exit 1; }
    git rev-parse HEAD > "$W/commit.txt"
    git status --porcelain --untracked-files=no > "$W/git-status.txt"
    frozen=$(awk '$1 == "frozen" {print $2}' bench/svc-target.frozen)
    [[ $frozen =~ ^[0-9a-f]{40}$ ]] || fail "bench/svc-target.frozen names no frozen commit"
    measured=(src Cargo.toml Cargo.lock .cargo build.rs rust-toolchain rust-toolchain.toml examples
      tests/common bench/svc_target_check.py bench/bundle.sh .just/bench.just
      docs/journal/2026-11-09-svc-target-registration.md)
    [ ! -s "$W/git-status.txt" ] || fail "the checkout has uncommitted changes"
    [ -z "$(git status --porcelain --untracked-files=all -- "${measured[@]}")" ] || fail "untracked files among the measured inputs"
    git cat-file -e "$frozen^{commit}" || fail "fetch the branch: the frozen commit $frozen is missing"
    if ! git diff --quiet "$frozen" HEAD -- "${measured[@]}"; then
      echo "the measured inputs differ from the frozen $frozen" > "$W/NOT-FROZEN.txt"
      fail "HEAD's measured inputs differ from the frozen $frozen"
    fi
    echo "frozen $frozen" > "$W/frozen.txt"
    mark
    # the executable Cargo reports building, wherever its target directory is; the build's
    # platform is rustc's host (build.txt), the one the predicate's compile-time x86-64 Linux
    # condition is decided for
    EXE=$(cargo build -q --release --example svc_target --message-format=json-render-diagnostics \
      | python3 -c 'import json, sys
    got = [m["executable"] for m in map(json.loads, sys.stdin) if m.get("reason") == "compiler-artifact" and m.get("executable") and m["target"]["name"] == "svc_target" and "example" in m["target"]["kind"]]
    sys.exit("cargo reported no svc_target executable") if len(got) != 1 else print(got[0])') \
      || fail "the build reported no svc_target executable"
    [ -x "$EXE" ] || fail "cargo's reported $EXE is not an executable"
    { echo "executable $EXE"; rustc -vV; cargo -V; uname -srm; } > "$W/build.txt"
    sha256sum "$EXE" | sed "s|$EXE|svc_target|" > "$W/inputs.txt"
    mark
    # the files discovery reads, read again by this shell just before the preflight (the
    # same paths, not the same reads: a diagnostic beside the record, which is what is
    # checked), each value or its read error: the process's status, cgroup membership and
    # mounts, cpuinfo, sysfs's online and present lists, every CPU's core, package and L3
    # files, and every cgroup v2 level's cpu.max and cgroup.type from the process's cgroup up
    # to the mount point
    mkdir "$W/raw"
    lscpu > "$W/raw/lscpu.txt" 2>&1 || true
    python3 - "$W/raw/reads.txt" <<'PY' || echo "the raw reads' script failed" >> "$W/raw/reads.txt"
    import glob, os, sys
    out = open(sys.argv[1], "w")
    def read(p):
        try:
            v = open(p).read()
            out.write(f"== {p}\n{v}" + ("" if v.endswith("\n") else "\n"))
        except OSError as e:
            out.write(f"== {p}\nREAD ERROR: {e.__class__.__name__}: {e}\n")
    for p in ("/proc/self/status", "/proc/self/cgroup", "/proc/self/mountinfo", "/proc/cpuinfo",
              "/sys/devices/system/cpu/online", "/sys/devices/system/cpu/present"):
        read(p)
    for d in sorted(glob.glob("/sys/devices/system/cpu/cpu[0-9]*"), key=lambda d: int(d.rsplit("cpu", 1)[1])):
        for f in ("topology/core_id", "topology/physical_package_id", "cache/index3/level", "cache/index3/size"):
            read(f"{d}/{f}")
    try:
        path = next(l[3:].strip() for l in open("/proc/self/cgroup") if l.startswith("0::"))
        mount = next(l.split(" - ")[0].split()[4] for l in open("/proc/self/mountinfo")
                     if " - " in l and l.split(" - ")[1].split()[0] == "cgroup2")
    except (OSError, StopIteration) as e:
        out.write(f"== the cgroup v2 levels\nNOT RESOLVED: {e.__class__.__name__}: {e}\n")
    else:
        d = os.path.normpath(mount + path)
        while True:
            for f in ("cpu.max", "cgroup.type"):
                read(f"{d}/{f}")
            if d == os.path.normpath(mount) or d == "/":
                break
            d = os.path.dirname(d)
    PY
    mark
    # once, bounded: TERM at 120 s, KILL 10 s after (so at most 130 s)
    status=0
    timeout --kill-after=10 120 "$EXE" > "$W/preflight.json" || status=$?
    echo "$status" > "$W/preflight.exit"
    [ "$(sha256sum "$EXE" | cut -d' ' -f1)" = "$(cut -d' ' -f1 "$W/inputs.txt")" ] \
      || { outcome="INCOMPLETE: the executable changed while it ran"; exit 3; }
    cat "$W/preflight.json"
    case "$status" in
      0|3) ;;
      124) outcome="INCOMPLETE: the preflight passed its 120 s bound and ended on TERM"; exit 3 ;;
      137) outcome="INCOMPLETE: the preflight ignored TERM at 120 s and was killed at 130 s"; exit 3 ;;
      *) outcome="INCOMPLETE: the preflight exited $status (see console.log)"; exit 3 ;;
    esac
    mark
    set +e
    python3 bench/svc_target_check.py "$W/preflight.json" --exit "$status" --out "$W/preflight-check.json"
    set -e
    verdict=$(python3 -c 'import json, sys; v = json.load(open(sys.argv[1])); print(v["verdict"] + ("" if not v["problems"] else ": " + "; ".join(v["problems"])))' "$W/preflight-check.json" 2>/dev/null || echo "")
    case "$verdict" in
      "") outcome="INCOMPLETE: the record's check wrote nothing" ;;
      *) mark; outcome="$verdict (see preflight.json)" ;;
    esac

# The scan without the scanner, on the workstation (docs/journal/2026-11-10-parallel-scan.md,
# section 5, registered and frozen before use): a research harness's two arms, one reading every
# block's symbols on a scanner thread and one finding blocks by magic and reading them on the
# workers, at 1 to 10 workers on three inputs. A diagnostic (RULES C1): it qualifies no
# production change. Run once; no retry. Its exit: 0 VALID (whatever the readings), 1 INVALID
# or REFUSED, 3 INCOMPLETE, kept through the bundle and `just submit`. About five minutes once
# built. The corpus's preparation, the build, the fault tests, the inputs' generation and
# anchoring, the checks, the cells, the reports and the bundle each run under a deadline in a
# process group of their own (bench/bounded.py): past it, the whole group gets TERM, then KILL
# 30 s later whatever its leader's state, and the group must be empty before the recipe goes
# on. A step past its deadline, or whose group can't be stopped, makes the run INVALID; what it
# wrote is bundled. The small queries (git, lscpu, taskset, reading /proc) are not bounded.
# The steps' deadlines sum to 18,600 s (5 h 10 min) before the graces, cleanup and the small
# queries: a ceiling, not an expected duration, and not a bound on the whole run. A bundle
# that fails or passes its deadline leaves the outcome INVALID and no .tar.gz to submit
# (bench/par_scan_finish.sh; exit 2).
#   just submit bench-par-scan
# A DRY value is the untimed check of the recipe itself: one round, and a check that the
# deadline stops a stalled child's group, a grandchild that ignores TERM under a parent that
# exits on it included. Never evidence; it never reads VALID:
#   just bench-par-scan 1

# Blocks found by magic and read on the workers, against one scanner thread, at 1 to 10 workers
bench-par-scan DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    # each attempt in a directory of its own, never overwritten
    B=$PWD/target/par-scan
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-par-scan: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    # a step in a process group of its own, under a deadline of SECS: the group gets TERM at
    # SECS and KILL 30 s later, and must then be empty. Exit 124 past the deadline, 125 if the
    # group could not be emptied, else the step's own status. Its output stays where it was sent
    bounded() { local secs=$1; shift; python3 bench/bounded.py "$secs" 30 "$@"; }
    deadline() { [ "$1" -eq 124 ] || [ "$1" -eq 125 ]; }
    # the outcome decides the exit, whatever the last command's status
    outcome="INCOMPLETE: stopped before the run finished (see console.log)"
    # finalisation (bench/par_scan_finish.sh): the outcome written, then the bundle under its
    # deadline. If the bundle fails or is late, the outcome is rewritten INVALID, no .tar.gz is
    # left for `just submit`, and the directory is kept: exit 2
    finish() {
      echo "bench-par-scan: OUTCOME: $outcome"
      rm -rf "$W/inputs"
      local fst=0
      bash bench/par_scan_finish.sh "$W" "$outcome" 600 bash bench/bundle.sh "$W" || fst=$?
      outcome=$(cat "$W/outcome.txt")
      [ "$fst" -eq 0 ] || { echo "bench-par-scan: OUTCOME: $outcome"; exit 2; }
      case "$outcome" in
        VALID*|DRY*) exit 0 ;;
        INVALID*|REFUSED*) exit 1 ;;
        *) exit 3 ;;
      esac
    }
    trap finish EXIT
    fail() { outcome="REFUSED: $*"; echo "bench-par-scan: $*"; exit 1; }
    # a step that passed its deadline: the registered INVALID, whatever step it was
    # (124: past its deadline; 125: its process group could not be stopped and reaped)
    late() { outcome="INVALID: $1 passed its deadline or could not be stopped (exit $st; $2)"; echo "bench-par-scan: $outcome"; exit 1; }
    ROUNDS=5
    WORKERS=1,2,4,6,8,10
    dry="{{DRY}}"
    if [ -n "$dry" ]; then
      ROUNDS=1
      echo "bench-par-scan: DRY RUN: one round, untimed; not evidence" | tee "$W/DRY-RUN.txt"
    fi
    # (the harness's fault injection is the dry run's alone, and only where it sets it below)
    [ -z "${PAR_SCAN_INJECT:-}" ] || fail "PAR_SCAN_INJECT is set ($PAR_SCAN_INJECT): a measured run takes no injected fault"
    unset PAR_SCAN_INJECT
    # a cell run's failure, classified: nothing if it succeeded, else the registered INVALID
    knee_outcome() {
      local st=$1 name=$2 log=$3
      [ "$st" -eq 0 ] && return 0
      if deadline "$st"; then echo "INVALID: the harness on $name passed its deadline or could not be stopped (exit $st; $log)"
      else echo "INVALID: the harness failed on $name ($log)"; fi
    }
    for tool in python3 git cargo; do
      command -v "$tool" > /dev/null || fail "needs $tool on PATH"
    done
    git rev-parse HEAD > "$W/commit.txt"
    printf 'head %s\n' "$(cat "$W/commit.txt")" > "$W/commits.txt"
    git status --porcelain --untracked-files=no > "$W/git-status.txt"
    # the registration's frozen commit (bench/par-scan.frozen): what is built and driven must
    # be as it was there, and committed
    frozen=$(awk '$1 == "frozen" {print $2}' bench/par-scan.frozen)
    [[ $frozen =~ ^[0-9a-f]{40}$ ]] || fail "bench/par-scan.frozen names no frozen commit"
    measured=(src Cargo.toml Cargo.lock .cargo build.rs rust-toolchain rust-toolchain.toml
      examples/par_scan.rs examples/ab.rs tests/common bench/bundle.sh bench/corpus.sh
      bench/wikidata.json bench/wikidata.py bench/par_scan_knee.py bench/par_scan_inputs.py
      bench/bounded.py bench/par_scan_finish.sh .just/bench.just
      docs/journal/2026-11-10-parallel-scan.md)
    [ ! -s "$W/git-status.txt" ] || fail "the checkout has uncommitted changes"
    [ -z "$(git status --porcelain --untracked-files=all -- "${measured[@]}")" ] || fail "untracked files among the measured inputs"
    git cat-file -e "$frozen^{commit}" || fail "fetch the branch: the frozen commit $frozen is missing"
    if ! git diff --quiet "$frozen" HEAD -- "${measured[@]}"; then
      echo "the measured inputs differ from the frozen $frozen" > "$W/NOT-FROZEN.txt"
      fail "HEAD's measured inputs differ from the frozen $frozen"
    fi
    echo "frozen $frozen" > "$W/frozen.txt"
    if [ -n "$dry" ]; then
      # the deadline itself, at 2 s and a 2 s grace: a stalled parent that exits on TERM, with
      # a stalled grandchild that answers TERM, then one that ignores it. Both stopped, and
      # the supervisor returns only once the group is empty
      alive() { local s; s=$(awk '{print $3}' "/proc/$1/stat" 2> /dev/null) && [ "$s" != Z ] && [ "$s" != X ]; }
      for trap in "" 'trap "" TERM;'; do
        what=${trap:+a grandchild that ignores TERM}; what=${what:-a grandchild that answers TERM}
        rm -f "$W/stall-pids.txt"
        st=0
        python3 bench/bounded.py 2 2 bash -c "echo \$\$ > \"\$1\"; ($trap exec sleep 600) & echo \$! >> \"\$1\"; wait" _ "$W/stall-pids.txt" || st=$?
        [ "$st" -eq 124 ] || fail "DRY: the deadline did not stop a stalled child with $what (exit $st)"
        for p in $(cat "$W/stall-pids.txt"); do
          ! alive "$p" || { kill -9 "$p" 2> /dev/null; fail "DRY: process $p ($what) outlived the deadline"; }
        done
        echo "DRY: a stalled child and $what: both stopped at the deadline (exit $st)" | tee -a "$W/stall-check.txt"
      done
    fi
    st=0; bounded 3600 bash bench/corpus.sh || st=$?
    deadline "$st" && late "the corpus's preparation" "console.log"
    [ "$st" -eq 0 ] || { outcome="INCOMPLETE: bench/corpus.sh failed (exit $st)"; exit 1; }
    lscpu > "$W/lscpu.txt"
    # where the run may execute: the harness pins nothing, so every thread inherits this. At
    # t workers a cell is t + 2 threads (the workers, the finder or scanner, and the caller,
    # which is the joiner): 10 workers are 12 threads sharing these CPUs. cpu.max is the file
    # at the mounted path, not necessarily the effective quota of a nested cgroup
    {
      echo "nproc $(nproc)"
      echo "shell affinity: $(taskset -cp $$ 2> /dev/null || grep Cpus_allowed_list /proc/self/status)"
      grep -E '^Cpus_allowed_list' /proc/self/status
      echo "cgroup: $(cat /proc/self/cgroup 2> /dev/null | tr '\n' ' ')"
      echo "cgroup cpu.max (the mounted path's file): $(cat /sys/fs/cgroup/cpu.max 2> /dev/null || echo none)"
      lscpu -e=CPU,CORE,SOCKET,NODE,ONLINE 2> /dev/null || true
    } > "$W/placement.txt"
    cat /proc/loadavg > "$W/loadavg-before.txt"
    st=0; bounded 3600 cargo build --release --example par_scan --example ab || st=$?
    deadline "$st" && late "the build" "console.log"
    [ "$st" -eq 0 ] || { outcome="INCOMPLETE: the build failed (exit $st)"; exit 1; }
    P=target/release/examples/par_scan
    # failure propagation: a panic at each role of each arm ends the decode, never hangs it
    st=0; bounded 300 "$P" - faults > "$W/faults.txt" 2>&1 || st=$?
    cat "$W/faults.txt"
    deadline "$st" && late "the fault tests" "faults.txt"
    [ "$st" -eq 0 ] || { outcome="INVALID: the fault tests failed (faults.txt)"; exit 1; }
    # the inputs: the corpus; its bytes at level 1 (Python's bz2, libbzip2); the crate's
    # records. Each with a decoded size recorded apart from the run, and checked against
    # libbzip2's decode: the manifest's for the corpus and the level-1 file, whose decode must
    # also have the corpus's decoded SHA-256; the generator's for the records
    I=$W/inputs
    mkdir "$I"
    st=0; bounded 600 target/release/examples/ab gen "$I/gen" 8 > "$W/gen.txt" 2>&1 || st=$?
    deadline "$st" && late "the inputs' generation" "gen.txt"
    [ "$st" -eq 0 ] || fail "ab gen failed (gen.txt)"
    st=0
    bounded 900 python3 bench/par_scan_inputs.py bench/wikidata.json corpora/wikidata.bz2 \
      "$W/gen.txt" "$I/gen/records.bz2" "$I" > "$W/inputs.json" || st=$?
    deadline "$st" && late "the inputs' anchoring" "console.log"
    [ "$st" -eq 0 ] || fail "the inputs are not as recorded (console.log)"
    cat "$W/inputs.json"
    if [ -n "$dry" ]; then
      # a failed getrusage in a cell (injected: the harness's stand-in that returns -1 and
      # writes nothing): the cell panics, no row is written, and the cells' classification
      # below makes it INVALID; its log is kept in the attempt
      st=0
      PAR_SCAN_INJECT=getrusage-fails bounded 300 "$P" "$I/records.bz2" knee 1 1 \
        > "$W/injected-getrusage.jsonl" 2> "$W/injected-getrusage.log" || st=$?
      o=$(knee_outcome "$st" "records, with an injected getrusage failure" injected-getrusage.log)
      case "$o" in INVALID*) ;; *) fail "DRY: an injected getrusage failure was not INVALID (exit $st)" ;; esac
      grep -q 'getrusage failed' "$W/injected-getrusage.log" || fail "DRY: the injected failure's panic is not in its log"
      [ ! -s "$W/injected-getrusage.jsonl" ] || fail "DRY: a cell was recorded despite a failed getrusage"
      echo "DRY: an injected getrusage failure: exit $st, no cell recorded, classified: $o" | tee "$W/injected-getrusage.txt"
    fi
    expected() { python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["inputs"][sys.argv[2]]["expected_bytes"])' "$W/inputs.json" "$1"; }
    readings=""
    for name in wikidata wikidata-l1 records; do
      # every arm's bytes equal to mibz2::decode's, and those to libbzip2's, or nothing is
      # timed (and the warm-up)
      st=0; bounded 900 "$P" "$I/$name.bz2" check > "$W/check-$name.txt" 2>&1 || st=$?
      if [ "$st" -ne 0 ]; then
        tail -5 "$W/check-$name.txt"
        deadline "$st" && late "the check on $name" "check-$name.txt"
        outcome="INVALID: the harness's bytes differ from mibz2::decode's or libbzip2's on $name (check-$name.txt)"
        exit 1
      fi
      st=0; bounded 1800 "$P" "$I/$name.bz2" knee "$ROUNDS" "$WORKERS" > "$W/runs-$name.jsonl" 2> "$W/harness-$name.log" || st=$?
      if [ "$st" -ne 0 ]; then
        tail -5 "$W/harness-$name.log"
        outcome=$(knee_outcome "$st" "$name" "harness-$name.log")
        echo "bench-par-scan: $outcome"
        exit 1
      fi
      st=0
      bounded 300 python3 bench/par_scan_knee.py "$W/runs-$name.jsonl" "$ROUNDS" "$WORKERS" "$W/report-$name.json" "$(expected "$name")" > "$W/summary-$name.md" || st=$?
      if [ "$st" -ne 0 ]; then
        deadline "$st" && late "the report on $name" "console.log"
        outcome="INVALID: runs-$name.jsonl is not the registered grid, or not the expected size"
        exit 1
      fi
      echo "## $name"; cat "$W/summary-$name.md"
      readings="$readings $name: $(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["reading"].split(":")[0])' "$W/report-$name.json");"
    done
    cat /proc/loadavg > "$W/loadavg-after.txt"
    if [ -n "$dry" ]; then
      outcome="DRY: the recipe ran end to end, one round, untimed; not evidence;$readings"
    else
      outcome="VALID:$readings"
    fi

# The cooperative ports (#335, #337, #339 stacked) against their base, on the i9's team path:
# wikidata wall at 8-20 threads. Decision rule set before the run: #145 LOG 6764355047.
bench-team-ports:
    git fetch -q origin research/team-mtf-port
    just bench-release-scaling f76f0e3cdeec9260179eacd5e1a111a5a434bec5 8f540ef1190689f59a279f081d8405f46669fba0 10 "8,10,12,16,20"

# #324 (run-record front) against its base on the i9, wikidata wall at 1-20 threads, the team path included.
# Pathfinder W2 (#145 PROPOSAL 6764488488). Decision: PERFORMANCE-POLICY.md, primary corpus.
bench-324-i9:
    git fetch -q origin perf/run-front-records
    just bench-release-scaling e88c063155c3e734e748e99ccda025393302720f 5e7b995471591eacdd5ae32cebfb8bbb578cbff5 10

# #359 (the team-runs port) against its base on the i9: wall at 6-20 threads on wikidata, and on
# text, records and random from `ab gen` at scale 16 (the CI bench's corpora, four times its scale,
# compressed at level 9). Pathfinder PROPOSAL 6771355497; the contrast frozen there (its base's
# source is master 910472e8's). Rule, written before the data: the note's §8
# (docs/journal/2026-11-10-team-runs-port.md, on #313 at 37268459).
bench-team-runs:
    #!/usr/bin/env bash
    set -euo pipefail
    git fetch -q origin perf/team-runs
    G=$PWD/target/team-runs-corpora
    rm -rf "$G"
    cargo build -q --release --example ab
    target/release/examples/ab gen "$G" 16
    just bench-release-scaling 58e0a4be697f740b339eae1089c40b567a9f6e93 ba52e4d6f05729b6317ac8b7b37e576d79b193d3 10 "6,8,10,12,16,20" "$G/text.bz2" "$G/records.bz2" "$G/random.bz2"

# Does 0.2.9's faster team path move the workers-to-teams crossover below 6 threads? The plan
# (mibz2: workers below 6, teams from 6) against forced teams of 2, 3 and 4, at 4, 5, 6 and 8
# threads on the i9, paired by round. Rule, written before the data: LOG on #145 (team threshold).
bench-team-threshold:
    just bench-team-size 20 "4,5,6,8"

# MONODROMY's cells kernel against production's records path on the i9 (rule: LOG on #145):
# the rauzy census on the bench's Wikidata sample, one thread pinned to core 2, five rounds a
# block (fastest kept), three repeats. Both clocks read the same run records; `ns_rec` is
# production's inversion stage since 0.2.8. Indicative of the kernel stage, not the decoder.
#   just bench-cells-vs-prod

# Cells kernel vs production's records path, 1 thread, 3 repeats
bench-cells-vs-prod:
    #!/usr/bin/env bash
    set -euo pipefail
    B=$PWD/target/cells-vs-prod
    W=$B/$(date -u +%Y%m%dT%H%M%SZ)
    mkdir -p "$B"
    mkdir "$W" || { echo "bench-cells-vs-prod: $W already exists; not reusing an attempt's directory"; exit 1; }
    exec > >(tee -a "$W/console.log") 2>&1
    cargo build -q --release --example rauzy --example windows
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" target/release/examples/windows "$B/wikidata.bz2"
    ln -sf "$B/wikidata.bz2" "$W/wikidata.bz2"
    lscpu > "$W/lscpu.txt"
    git rev-parse HEAD > "$W/commit.txt"
    for rep in 1 2 3; do
      taskset -c 2 target/release/examples/rauzy "$B/wikidata.bz2" 1 65536 5 > "$W/census-$rep.jsonl"
    done
    python3 bench/cells_vs_prod.py "$W/summary.json" "$W"/census-*.jsonl | tee "$W/summary.txt"
    bash bench/bundle.sh "$W"

# #361: i9 one-core inlining diagnostic, frozen before data.
# Exact contrast and decision rule: docs/journal/2026-11-10-onecore-inline-i9.md.
# Existing release-scaling harness, 10 paired rounds, Wikidata, one thread.
bench-onecore-inline-i9:
    git fetch -q origin perf/onecore-walk-inline
    just bench-release-scaling d33787e138426cb441db6975f54b2eccca02e89a b65b2aa54488f072cf005b8fe62461c32e6ef083 10 "1"


# Prepared cells live-path diagnostic; separate Coordinator admission still required.
# Ten balanced paired rounds, three corpora, original readers × trace off/on.
[positional-arguments]
bench-cells-live-path cpu corpora:
    bash bench/cells-gap/live/run.sh "$1" "$2"

# The 0.3.0 candidate (Cells on the calling thread and in workers, behind the 64r < n gate)
# against master on the i9 at every thread count, with production's plan (mibz2) and with
# forced workers (mibz2-workers) in both builds: is the candidate faster where it changes
# the decoder (below 6 threads), level where it does not (teams, from 6), and do workers
# running Cells beat teams at 10 and 20 threads? Rule, written before the data: LOG on #145
# (cells scaling). Wikidata, text and pattern, paired by round. About 15 minutes.
#   just submit bench-cells-scaling
bench-cells-scaling OLD="6dec95ba6aaf59d5134e5ab119fd52433e2032ee" ROUNDS="10" THREADS="1,2,4,6,8,10,20":
    #!/usr/bin/env bash
    set -euo pipefail
    B=$PWD/target/cells-scaling
    mkdir -p "$B"
    O=$B/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-cells-scaling: $(git rev-parse HEAD) against {{OLD}}"
    git rev-parse HEAD > "$O/new.txt"
    echo "{{OLD}}" > "$O/old.txt"
    cargo build -q --release --example ab --example windows
    NEWAB=$PWD/target/release/examples/ab
    [ -d "$B/build-{{OLD}}" ] || git worktree add -q --detach "$B/build-{{OLD}}" "{{OLD}}"
    (cd "$B/build-{{OLD}}" && cargo build -q --release --example ab)
    OLDAB=$B/build-{{OLD}}/target/release/examples/ab
    # the identities measured, checked rather than assumed from a reused directory
    [ "$(git -C "$B/build-{{OLD}}" rev-parse HEAD)" = "{{OLD}}" ] \
      || { echo "bench-cells-scaling: build-{{OLD}} is not at {{OLD}}"; exit 1; }
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-cells-scaling: the checkout has local changes"; exit 1; }
    sha256sum "$NEWAB" "$OLDAB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    [ -f "$B/wikidata.bz2" ] || python3 bench/wikidata.py build bench/wikidata.json "$dir" \
      target/release/examples/windows "$B/wikidata.bz2"
    [ -f "$B/gen/text.bz2" ] || "$NEWAB" gen "$B/gen" 16
    sha256sum "$B/wikidata.bz2" "$B/gen/text.bz2" "$B/gen/pattern.bz2" | tee "$O/inputs.sha256"
    "$NEWAB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    hold=(); hold_cpu=${HOLD_CPU:-auto}
    if [ "$hold_cpu" != off ]; then hold=(--hold-cpu "$hold_cpu" --hold-max-threads 10); fi
    "$NEWAB" run "$O/runs.jsonl" \
      --arms "mibz2,mibz2@$OLDAB,mibz2-workers,mibz2-workers@$OLDAB" \
      --threads "{{THREADS}}" --rounds {{ROUNDS}} --spread "${hold[@]}" \
      "$B/wikidata.bz2" "$B/gen/text.bz2" "$B/gen/pattern.bz2"
    "$NEWAB" summary "$O/runs.jsonl" --ref "mibz2@$OLDAB" | tee "$O/summary.txt"
    bash bench/bundle.sh "$O"

# The Cells memory-dose experiment (#145, LOG 6879466310, its design and rule registered
# before any data, and its amendment adding C16): does memory traffic cause the Workers +
# Cells plateau? Four builds of this commit's `ab` with the research feature `dose`
# (src/dose.rs), each in its own target directory: P0, P8 and P16 stream through 0, 8 and
# 16 MB of per-worker scratch for each block Cells admits (one read and one write of every
# 64-byte line); C16 instead chases a random single cycle through 16 MB, one dependent load
# a line (MIBZ2_DOSE_KIND=chase). Each decodes nothing more, its output byte-identical. Run
# as the arms mibz2-workers@<each ab> (forced Workers + Cells) on Wikidata, paired by round,
# with the held spinner as bench-cells-scaling holds it. bench/dose.py reads the raw runs:
# c(t) = wall(P16)/wall(P0), c(10)/c(1) with its 95% interval, the verdict (LEVER, NOT THE
# LEVER or INCONCLUSIVE) by the LOG's rule on it, and P8 and C16 the same way, reported and
# not gating; and the validity. A C5 workstation run (the i9), about 35 minutes.
#   just submit bench-cells-dose
bench-cells-dose ROUNDS="10" THREADS="1,4,6,8,10":
    #!/usr/bin/env bash
    set -euo pipefail
    B=$PWD/target/cells-dose
    mkdir -p "$B"
    O=$B/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-cells-dose: $(git rev-parse HEAD), rounds {{ROUNDS}}, threads {{THREADS}}"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-cells-dose: the checkout has local changes"; exit 1; }
    git rev-parse HEAD > "$O/commit.txt"
    # (the four arms, P0, P8, P16 and C16, in bench/dose.py's order: one commit, the dose
    # fixed at compile time, each in its own target dir)
    specs=(p0:stream:0 p8:stream:8 p16:stream:16 c16:chase:16)
    arms=()
    for spec in "${specs[@]}"; do
      IFS=: read -r name kind mb <<< "$spec"
      MIBZ2_DOSE_KIND=$kind MIBZ2_DOSE_MB=$mb CARGO_TARGET_DIR="$B/target-$name" \
        cargo build -q --release --features dose --example ab
      arms+=("mibz2-workers@$B/target-$name/release/examples/ab")
    done
    cargo build -q --release --example windows
    AB0=$B/target-p0/release/examples/ab
    sha256sum "$B"/target-{p0,p8,p16,c16}/release/examples/ab | tee "$O/binaries.sha256"
    [ "$(cut -d' ' -f1 "$O/binaries.sha256" | sort -u | wc -l)" = 4 ] \
      || { echo "bench-cells-dose: the four builds are not four binaries"; exit 1; }
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    [ -f "$B/wikidata.bz2" ] || python3 bench/wikidata.py build bench/wikidata.json "$dir" \
      target/release/examples/windows "$B/wikidata.bz2"
    sha256sum "$B/wikidata.bz2" | tee "$O/inputs.sha256"
    # (each build checked to be its dose, and the dose seen engaging, before the timed runs)
    for spec in "${specs[@]}"; do
      IFS=: read -r name kind mb <<< "$spec"
      line=$("$B/target-$name/release/examples/ab" child mibz2-workers 1 "$B/wikidata.bz2")
      echo "preflight $name: $(echo "$line" | python3 -c 'import json,sys; r=json.load(sys.stdin); print("dose", r.get("dose_kind"), r.get("dose_mb"), "MB, dose_blocks", r.get("dose_blocks"), "wall", r.get("wall"), "hash", r.get("hash"))')"
      echo "$line" | python3 -c "import json,sys; r=json.load(sys.stdin); sys.exit(int(r.get('dose_mb') != $mb or r.get('dose_kind') != '$kind' or bool(r.get('err'))))" \
        || { echo "bench-cells-dose: the $name build is not at its dose, or failed"; exit 1; }
    done
    "$AB0" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    hold=(); hold_cpu=${HOLD_CPU:-auto}
    if [ "$hold_cpu" != off ]; then hold=(--hold-cpu "$hold_cpu" --hold-max-threads 10); fi
    arm_list=$(IFS=,; echo "${arms[*]}")
    "$AB0" run "$O/runs.jsonl" --arms "$arm_list" \
      --threads "{{THREADS}}" --rounds {{ROUNDS}} --spread "${hold[@]}" "$B/wikidata.bz2"
    "$AB0" summary "$O/runs.jsonl" --ref "${arms[0]}" | tee "$O/summary.txt" \
      || echo "bench-cells-dose: ab summary failed"
    python3 bench/dose.py "$O/runs.jsonl" --arms "$arm_list" --threads "{{THREADS}}" \
      --rounds {{ROUNDS}} --out "$O/dose" \
      || echo "bench-cells-dose: the runs are not valid (dose.md lists why)"
    bash bench/bundle.sh "$O"

# The working-set premise test (#145, LOG 6880984644, registered before any data): does
# Cells' DRAM traffic per output byte grow with the number of Cells working sets live at
# once? The dose run's P0 build of this commit's `ab` (the research feature `dose`,
# MIBZ2_DOSE_MB=0, stream: its dose_blocks counter shows Cells engaged at no added traffic),
# forced Workers + Cells (`ab child mibz2-workers <t>`) on the Wikidata corpus
# bench-cells-dose builds, at each thread count in a rotated order for each repetition.
# bench/cells_imc.py takes the readings with bench/imc.py's paired-idle curve: the memory
# controller's uncore_imc/data_reads and data_writes under `sudo perf stat -a`, each
# reading (LOOPS decodes in one process chain; auto: the fastest reading at least 2.5 s)
# paired with an idle reading of PAIR seconds just before it; then, reported only, the same
# roster's process-scoped mem_load_retired.l3_miss. It reads them: b(t), R = b(10)/b(3)
# with its paired log-t 95% interval, the verdict (PREMISE HOLDS, PREMISE FAILS or
# INCONCLUSIVE) by the LOG's rule, and the LOG's validity (INVALID on any failure). It
# stops first, and clearly, where the counters cannot count (a VM, no perf, no sudo). It
# asks for sudo's password once at the start (sudo -v), and refreshes it each repetition.
# A C5 workstation run (the i9), about 20 minutes.
#   just submit bench-cells-imc
bench-cells-imc REPS="10" THREADS="1,2,3,4,6,8,10" LOOPS="auto" PAIR="3":
    #!/usr/bin/env bash
    set -euo pipefail
    B=$PWD/target/cells-imc
    mkdir -p "$B"
    O=$B/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-cells-imc: $(git rev-parse HEAD), reps {{REPS}}, threads {{THREADS}}, loops {{LOOPS}}, idle pairs {{PAIR}} s"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-cells-imc: the checkout has local changes"; exit 1; }
    git rev-parse HEAD > "$O/commit.txt"
    # (the counters first: nothing is built or run where they cannot count)
    python3 bench/cells_imc.py probe \
      || { echo "bench-cells-imc: the memory controller's counters are not available here; no readings taken"; exit 1; }
    # (the dose run's P0 build, in its own target dir)
    MIBZ2_DOSE_KIND=stream MIBZ2_DOSE_MB=0 CARGO_TARGET_DIR="$B/target-p0" \
      cargo build -q --release --features dose --example ab
    cargo build -q --release --example windows
    AB=$B/target-p0/release/examples/ab
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    [ -f "$B/wikidata.bz2" ] || python3 bench/wikidata.py build bench/wikidata.json "$dir" \
      target/release/examples/windows "$B/wikidata.bz2"
    sha256sum "$B/wikidata.bz2" | tee "$O/inputs.sha256"
    # (the build checked to be P0, and Cells seen engaging on all 196 blocks, before the readings)
    line=$("$AB" child mibz2-workers 1 "$B/wikidata.bz2")
    echo "preflight: $line"
    echo "$line" | python3 -c "import json,sys; r=json.load(sys.stdin); sys.exit(int(r.get('dose_mb') != 0 or r.get('dose_kind') != 'stream' or r.get('dose_blocks') != 196 or bool(r.get('err'))))" \
      || { echo "bench-cells-imc: the build is not P0, Cells did not engage on all 196 blocks, or the decode failed"; exit 1; }
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    python3 bench/cells_imc.py collect --ab "$AB" --corpus "$B/wikidata.bz2" \
      --threads "{{THREADS}}" --reps {{REPS}} --loops {{LOOPS}} --pair {{PAIR}} \
      --out "$O/readings.jsonl" || echo "bench-cells-imc: the readings stopped early"
    python3 bench/cells_imc.py analyse "$O/readings.jsonl" --threads "{{THREADS}}" \
      --reps {{REPS}} --out "$O/cells-imc" \
      || echo "bench-cells-imc: the readings are not valid (cells-imc.md lists why)"
    bash bench/bundle.sh "$O"

# The crossover (COOP_MIN_CORES = 6, src/parallel.rs): the shipped decoder (`mibz2`, teams from
# 6 physical cores) against one block a thread forced at every count (`mibz2-workers-w`,
# `Plan::Workers`, Cells inverting, with the default's window of 4 blocks a thread), on this machine, at master. Set on 28 October from the
# workstation scaling (Workers at its peak at 4); the Workers path has since gained Cells and
# two slot layouts. Decision rule: #145 LOG on the queue entry, posted before the data.
bench-crossover ROUNDS="10" THREADS="4,5,6,7,8,9,10,12,16,20" ARCHITECTURES="dense-anchor":
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/crossover
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    case "{{ARCHITECTURES}}" in
      dense-anchor|only-dense-anchor|off) ;;
      *) echo "unknown architecture panel: {{ARCHITECTURES}}"; exit 2 ;;
    esac
    # The same architecture panel is revisited after decoder changes. No dispatch
    # threshold is inferred here; exact-head production adoption remains separate.
    if [ "{{ARCHITECTURES}}" = only-dense-anchor ]; then
      mkdir "$O/architecture"
      rc=0
      python3 bench/composition-transfer/screen.py "$O/architecture" --crossover || rc=$?
      bash bench/bundle.sh "$O"
      exit "$rc"
    fi
    echo "bench-crossover (the team threshold, RELEASING.md 5a): mibz2 (shipped plan) against mibz2-workers-w (one block a thread), mibz2-team2 and mibz2-team3 (teams), each with the default window, at $(git rev-parse HEAD)"
    cargo build -q --release --example ab --example windows
    AB=$PWD/target/release/examples/ab
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    hold=(); hold_cpu=${HOLD_CPU:-auto}
    [ "$hold_cpu" = off ] || hold=(--hold-cpu "$hold_cpu" --hold-max-threads 10)
    "$AB" run "$O/runs.jsonl" --arms "mibz2,mibz2-workers-w,mibz2-team2,mibz2-team3" \
      --threads "{{THREADS}}" --rounds {{ROUNDS}} --spread "${hold[@]}" "$W/wikidata.bz2"
    "$AB" summary "$O/runs.jsonl" --ref mibz2 | tee "$O/summary.txt"
    git rev-parse HEAD > "$O/commit.txt"
    if [ "{{ARCHITECTURES}}" = dense-anchor ]; then
      # Reported beside the plan panel, never gating it: a noisy or incomplete research cell
      # is recorded in architecture/outcome.txt and does not fail the release recalibration.
      mkdir "$O/architecture"
      python3 bench/composition-transfer/screen.py "$O/architecture" --crossover \
        || echo "architecture panel exit $? (reported only; the plan panel stands)"
    fi
    bash bench/bundle.sh "$O"

# The dense-anchor architecture panel alone, as one argument-free queueable recipe
# (docs/journal/2026-12-03-dense-anchor-crossover.md; claim dense-anchor-crossover). The queue's
# args= column splits on commas, so it cannot pass bench-crossover's THREADS list; this recipe
# runs exactly the registered grid. Diagnostic only: it decides no production default.
bench-dense-anchor-crossover:
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/dense-anchor-crossover
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    git rev-parse HEAD > "$O/commit.txt"
    rc=0
    python3 bench/composition-transfer/screen.py "$O/architecture" --crossover || rc=$?
    cp "$O/architecture/outcome.txt" "$O/outcome.txt" 2>/dev/null \
      || echo "INCOMPLETE (screen exit $rc before an outcome)" > "$O/outcome.txt"
    bash bench/bundle.sh "$O"
    exit "$rc"

# The lazy crossover (#145 QUEUED 6903395401, whose adoption rule is frozen there before the
# data; the memory dose is 6903426694's): from how many threads should a worker invert with
# lazy letters, and how far up do workers with lazy letters beat the teams? The shipped
# decoder (`mibz2`), one block a thread with a slot for every letter (`mibz2-workers-eager`)
# and with lazy letters (`mibz2-workers-lazy`), whatever the thread count, and the plain
# teams of two and three (`mibz2-team2`, `mibz2-team3`). Then the two workers arms at 1 and
# 10 threads for the memory dose (reported, not a gate). On this machine, at the commit
# checked out.
bench-lazy-crossover ROUNDS="10" THREADS="4,6,7,8,9,10,12,14,16,20":
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/lazy-crossover
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-lazy-crossover (#145 QUEUED 6903395401, its rule frozen there): mibz2 (shipped plan), mibz2-workers-eager and mibz2-workers-lazy (one block a thread, a slot for every letter or lazy letters), mibz2-team2 and mibz2-team3 (teams), at {{THREADS}} threads, {{ROUNDS}} paired rounds, on Wikidata; then the two workers arms at 1 and 10 threads (the memory dose), at $(git rev-parse HEAD)"
    cargo build -q --release --example ab --example windows
    AB=$PWD/target/release/examples/ab
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    hold=(); hold_cpu=${HOLD_CPU:-auto}
    [ "$hold_cpu" = off ] || hold=(--hold-cpu "$hold_cpu" --hold-max-threads 10)
    "$AB" run "$O/runs.jsonl" --arms "mibz2,mibz2-workers-eager,mibz2-workers-lazy,mibz2-team2,mibz2-team3" \
      --threads "{{THREADS}}" --rounds {{ROUNDS}} --spread "${hold[@]}" "$W/wikidata.bz2"
    # the rule's readings: the sanity case against the shipped plan; lazy letters against a
    # slot for every letter (the kernel's switch point); lazy letters against each team arm
    # (the team threshold)
    "$AB" summary "$O/runs.jsonl" --ref mibz2 | tee "$O/summary.txt"
    "$AB" summary "$O/runs.jsonl" --ref mibz2-workers-eager | tee "$O/summary-eager.txt"
    "$AB" summary "$O/runs.jsonl" --ref mibz2-team2 | tee "$O/summary-team2.txt"
    "$AB" summary "$O/runs.jsonl" --ref mibz2-team3 | tee "$O/summary-team3.txt"
    # the memory dose: a block's CPU time among nine others over its CPU time alone
    "$AB" run "$O/dose.jsonl" --arms "mibz2-workers-eager,mibz2-workers-lazy" \
      --threads "1,10" --rounds {{ROUNDS}} --spread "${hold[@]}" "$W/wikidata.bz2"
    python3 bench/lazy_crossover.py "$O/runs.jsonl" "$O/dose.jsonl" | tee "$O/dose.txt" \
      || echo "bench-lazy-crossover: the dose reading is not valid (dose.txt says why)"
    git rev-parse HEAD > "$O/commit.txt"
    bash bench/bundle.sh "$O"

# Cores less one (#481), its adoption run (the registration on #145, posted before the data):
# whether production's plan past the physical cores should be one lazy worker a core but one,
# with the window scaled to the workers. Master's decoder (`mibz2@build-master`, built at
# MASTER, the commit this branch has merged) against this commit's (`mibz2`), each its own
# production plan: on the i9, 12, 16 and 20 threads asked are ten workers on master and nine
# here (judged); 9 and 10 threads asked build the same decoder in both (controls, which void
# the run if either moves). COPIES copies of the Wikidata sample (the gain family) and the
# text corpus (a loss and memory guard). The spinner is held only where a core is free (at 9
# threads): no run shares a decoder core. `bench/two_arm.py` checks the records whole, then
# reads the verdict.
bench-cores-less-one MASTER="4ffe2bcbef1d4296e7d7bdf35ba3972c03edd6e3" COPIES="4" ROUNDS="10" JUDGED="12,16,20" CONTROLS="9,10":
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/cores-less-one
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-cores-less-one (#481's adoption registration on #145): mibz2 at $(git rev-parse HEAD) against mibz2 at {{MASTER}}, production's plan each, on {{COPIES}} copies of the Wikidata sample and on text, judged at {{JUDGED}} threads, controls at {{CONTROLS}}, {{ROUNDS}} paired rounds"
    git merge-base --is-ancestor "{{MASTER}}" HEAD \
      || { echo "bench-cores-less-one: {{MASTER}} is not merged into this commit"; exit 1; }
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-cores-less-one: the checkout has local changes"; exit 1; }
    # both builds by the one toolchain the gates were counted with (#145: 1.99.1, the repo's pin)
    export RUSTUP_TOOLCHAIN=1.99.1
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-cores-less-one: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --release --example ab --example windows
    AB=$PWD/target/release/examples/ab
    [ -d "$W/build-master" ] || git worktree add -q --detach "$W/build-master" "{{MASTER}}"
    git -C "$W/build-master" checkout -q --detach "{{MASTER}}"
    # (the baseline is built from a clean source: a detached checkout keeps local changes)
    [ -z "$(git -C "$W/build-master" status --porcelain)" ] \
      || { echo "bench-cores-less-one: build-master has local changes"; git -C "$W/build-master" status --short; exit 1; }
    (cd "$W/build-master" && cargo build -q --release --example ab)
    MAB=$W/build-master/target/release/examples/ab
    # the identities measured, checked rather than assumed from a reused directory
    [ "$(git -C "$W/build-master" rev-parse HEAD)" = "{{MASTER}}" ] \
      || { echo "bench-cores-less-one: build-master is not at {{MASTER}}"; exit 1; }
    git rev-parse HEAD > "$O/commit.txt"
    echo "{{MASTER}}" > "$O/master.txt"
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    (cd "$W/build-master" && { rustc -vV; cargo -vV; }) | cmp -s - "$O/toolchain.txt" \
      || { echo "bench-cores-less-one: the two builds' toolchains differ"; exit 1; }
    sha256sum "$AB" "$MAB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    [ -f "$W/gen/text.bz2" ] || "$AB" gen "$W/gen" 16 >/dev/null
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$W/gen/text.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    free=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { free=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    "$AB" run "$O/judged.jsonl" --arms "mibz2@$MAB,mibz2" \
      --threads "{{CONTROLS}},{{JUDGED}}" --rounds {{ROUNDS}} --spread "${free[@]}" \
      "$W/wikidata-x{{COPIES}}.bz2" "$W/gen/text.bz2"
    "$AB" summary "$O/judged.jsonl" --ref "mibz2@$MAB" | tee "$O/summary.txt"
    python3 bench/two_arm.py "$O/judged.jsonl" --ref mibz2@build-master --cand mibz2 \
      --main wikidata-x{{COPIES}} --guard text --judged "{{JUDGED}}" --controls "{{CONTROLS}}" \
      --rounds {{ROUNDS}} --env "$O/env.json" --cores 10 --cpus 20 --hold-max-threads "$hold_max" \
      | tee "$O/verdict.txt" \
      || echo "bench-cores-less-one: VOID, no verdict (verdict.txt says why); the bundle is kept"
    bash bench/bundle.sh "$O"

# 12-byte rules (#506), their adoption run (the registration on #145, posted before the data):
# whether production's lazy kernel should store each rule in 12 bytes, not 16
# (`bwt::W12LazyCells`). Master's decoder (`mibz2@build-master`, built at MASTER, the commit
# this branch has merged) against this commit's with the lazy kernel replaced wherever
# production runs lazy workers (`mibz2-w12`, `BzReader::parallel_lazy_as`): the same plan,
# window and threads. Both built by rustc 1.99.1, the toolchain the VM gate was counted with.
# Judged at 8, 9, 10, 12 and 20 threads asked; COPIES copies of the Wikidata sample (the gain
# family) and the text corpus (a loss and memory guard). The spinner is held only where a core
# is free (at 8 and 9 threads): no run shares a decoder core. `bench/two_arm.py` checks the
# records and the machine whole, then reads the verdict. Then a diagnostic that decides
# nothing: L2 misses and references a byte at 10 threads, the two arms under `perf stat`
# (`bench/counters.py --events l2`), if `kernel.perf_event_paranoid` is 1 or less.
bench-w12 MASTER="cf5c03e61a3c9dc37068e69158d98affdd96ab34" COPIES="4" ROUNDS="10" JUDGED="8,9,10,12,20" REPS="10":
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/w12
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-w12 (#506's adoption registration on #145): mibz2-w12 at $(git rev-parse HEAD) against mibz2 at {{MASTER}}, production's plan each, on {{COPIES}} copies of the Wikidata sample and on text, judged at {{JUDGED}} threads, {{ROUNDS}} paired rounds; then L2 counters at 10 threads, {{REPS}} reps"
    git merge-base --is-ancestor "{{MASTER}}" HEAD \
      || { echo "bench-w12: {{MASTER}} is not merged into this commit"; exit 1; }
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-w12: the checkout has local changes"; exit 1; }
    # both builds by the one toolchain the gates were counted with (#145: 1.99.1, the repo's pin)
    export RUSTUP_TOOLCHAIN=1.99.1
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-w12: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --release --example ab --example windows
    AB=$PWD/target/release/examples/ab
    [ -d "$W/build-master" ] || git worktree add -q --detach "$W/build-master" "{{MASTER}}"
    git -C "$W/build-master" checkout -q --detach "{{MASTER}}"
    # (the baseline is built from a clean source: a detached checkout keeps local changes)
    [ -z "$(git -C "$W/build-master" status --porcelain)" ] \
      || { echo "bench-w12: build-master has local changes"; git -C "$W/build-master" status --short; exit 1; }
    (cd "$W/build-master" && cargo build -q --release --example ab)
    MAB=$W/build-master/target/release/examples/ab
    # the identities measured, checked rather than assumed from a reused directory
    [ "$(git -C "$W/build-master" rev-parse HEAD)" = "{{MASTER}}" ] \
      || { echo "bench-w12: build-master is not at {{MASTER}}"; exit 1; }
    git rev-parse HEAD > "$O/commit.txt"
    echo "{{MASTER}}" > "$O/master.txt"
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    (cd "$W/build-master" && { rustc -vV; cargo -vV; }) | cmp -s - "$O/toolchain.txt" \
      || { echo "bench-w12: the two builds' toolchains differ"; exit 1; }
    sha256sum "$AB" "$MAB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    [ -f "$W/gen/text.bz2" ] || "$AB" gen "$W/gen" 16 >/dev/null
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$W/gen/text.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    free=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { free=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    "$AB" run "$O/judged.jsonl" --arms "mibz2@$MAB,mibz2-w12" \
      --threads "{{JUDGED}}" --rounds {{ROUNDS}} --spread "${free[@]}" \
      "$W/wikidata-x{{COPIES}}.bz2" "$W/gen/text.bz2"
    "$AB" summary "$O/judged.jsonl" --ref "mibz2@$MAB" | tee "$O/summary.txt"
    python3 bench/two_arm.py "$O/judged.jsonl" --ref mibz2@build-master --cand mibz2-w12 \
      --main wikidata-x{{COPIES}} --guard text --judged "{{JUDGED}}" --controls "" \
      --rounds {{ROUNDS}} --env "$O/env.json" --cores 10 --cpus 20 --hold-max-threads "$hold_max" \
      | tee "$O/verdict.txt" \
      || echo "bench-w12: VOID, no verdict (verdict.txt says why); the bundle is kept"
    # the L2 diagnostic (decides nothing): skipped, and said so, where perf cannot count
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 1 ]; then
      perf --version | tee "$O/perf_version.txt"
      python3 bench/counters.py run --ab "$AB" --arm "mibz2@$MAB" --arm mibz2-w12 --events l2 \
        --threads 10 --reps {{REPS}} --file "$W/wikidata.bz2" --out "$O/counters.jsonl"
      python3 bench/counters.py report "$O/counters.jsonl" --ref "mibz2@$MAB" --cand mibz2-w12 --events l2 \
        --threads 10 --reps {{REPS}} | tee "$O/counters.txt" \
        || echo "bench-w12: the L2 diagnostic is VOID (counters.txt says why); the verdict stands"
    else
      echo "bench-w12: the L2 diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 1); the verdict stands" | tee "$O/counters.txt"
    fi
    bash bench/bundle.sh "$O"

# The memory lever (#145 QUEUED 6901989466; decision rule LOG 6902022809, posted before the
# data): is memory per core what holds one block a thread back at 10 threads? The shipped
# decoder (`mibz2`) and one block a thread (`mibz2-workers-w`), as bench-crossover has them,
# against one block a thread with each of the experiment's two opt-in Cells kernels
# (`memory-lever` feature, src/cells_lever.rs): lazy letters (`mibz2-workers-w-lazy`), and
# rules staged and stored past the cache (`mibz2-workers-w-nt`). Each memory arm is read
# against `mibz2-workers-w`. On this machine, at the commit checked out.
bench-memory-lever ROUNDS="10" THREADS="4,6,8,9,10,12":
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/memory-lever
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-memory-lever (#145 QUEUED 6901989466, rule LOG 6902022809): mibz2 (shipped plan) and mibz2-workers-w (one block a thread) against mibz2-workers-w-lazy and mibz2-workers-w-nt (one block a thread with Cells' lazy letters, or its rules stored past the cache), at {{THREADS}} threads, {{ROUNDS}} paired rounds, on Wikidata"
    cargo build -q --release --features memory-lever --example ab --example windows
    AB=$PWD/target/release/examples/ab
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    hold=(); hold_cpu=${HOLD_CPU:-auto}
    [ "$hold_cpu" = off ] || hold=(--hold-cpu "$hold_cpu" --hold-max-threads 10)
    "$AB" run "$O/runs.jsonl" --arms "mibz2,mibz2-workers-w,mibz2-workers-w-lazy,mibz2-workers-w-nt" \
      --threads "{{THREADS}}" --rounds {{ROUNDS}} --spread "${hold[@]}" "$W/wikidata.bz2"
    # the rule's readings: the sanity case against the shipped plan, each memory arm against
    # one block a thread, and the sign count of its case 3
    "$AB" summary "$O/runs.jsonl" --ref mibz2 | tee "$O/summary.txt"
    "$AB" summary "$O/runs.jsonl" --ref mibz2-workers-w | tee "$O/summary-workers.txt"
    python3 bench/memory_lever.py "$O/runs.jsonl" | tee "$O/lever.txt" \
      || echo "bench-memory-lever: the sign reading is not valid (lever.txt says why)"
    git rev-parse HEAD > "$O/commit.txt"
    bash bench/bundle.sh "$O"

# The moonshot scorer (bench/moonshot/README.md): a candidate inverse-BWT kernel, a Rust source
# file (bench/moonshot/candidates/template.rs), checked byte for byte against libbzip2, timed
# against 0.5.6's kernel in the shipped workers, and run through the contention proxy
# (chaingrind, with Valgrind). Container evidence only: CI's bench and the i9 decide.
#   just moonshot-score bench/moonshot/candidates/opend.rs --rounds 5
moonshot-score candidate *args:
    #!/usr/bin/env bash
    set -euo pipefail
    bash bench/moonshot/corpus.sh corpora/wikidata.bz2 > /dev/null
    python3 bench/moonshot/moonshot.py score "{{candidate}}" {{args}}

# The register's best production-eligible candidate per scorer version, and each worker count's
# leader (bench/moonshot/README.md, "The register"); faster ineligible ones listed apart.
#   just moonshot-best register.jsonl
moonshot-best register:
    python3 bench/moonshot/moonshot.py best "{{register}}"

# The scorer's retrospective (bench/moonshot/README.md, "The retrospective"): every candidate's
# local forecast (scores, register lines) beside every later independent CI or i9 result for the
# same frozen source, with each prediction's error; accuracy by scorer version, counting only
# forecasts whose host and W match. Read-only: it fits nothing.
#   just moonshot-eval research/astra-e
moonshot-eval *dirs:
    python3 bench/moonshot/eval.py {{dirs}}

# The scorer's i9 calibration run (bench/moonshot/README.md, "Calibration"; its rule posted on
# #145 before any data): the reference arms in the shipped workers, kernel-only (lazy, 0.5.6's
# LazyCells; opend; open; cells, eager), paired and alternating at WORKERS workers, unpinned,
# SETTLE s apart, on COPIES copies of the Wikidata sample, each run's stall counters by perf
# stat, the mean L3-miss latency among them. Decides nothing in production: the scorer, frozen
# at the commit its #145 LOG names (kappa fitted on the open-return bundle's opend 7/28 alone),
# predicts every cell of this run, so every cell is held out. Its builds and corpora are
# deleted at the end; only the bundle stays. About 20 minutes.
# DRY (untimed, no counters, two rounds, not evidence) is the 5th positional argument: `just`
# has no keyword arguments, so `DRY=1` alone would be taken as ROUNDS (and is refused):
#   just bench-moonshot-calibrate 10 2 4 1,2,4,7,8,10 1
bench-moonshot-calibrate ROUNDS="10" SETTLE="2" COPIES="4" WORKERS="1,2,4,7,8,10" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    [[ "{{ROUNDS}}" =~ ^[0-9]+$ ]] \
      || { echo "bench-moonshot-calibrate: ROUNDS is {{ROUNDS}}: DRY is the 5th positional argument (just bench-moonshot-calibrate 10 2 4 1,2,4,7,8,10 1)"; exit 1; }
    W=$PWD/target/moonshot-calibrate
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-moonshot-calibrate (bench/moonshot/README.md): lazy, opend, open and cells in the shipped workers at {{WORKERS}} workers, unpinned, {{ROUNDS}} paired rounds, settle {{SETTLE}} s, {{COPIES}} copies of the Wikidata sample, at $(git rev-parse HEAD)"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-moonshot-calibrate: the checkout has local changes"; exit 1; }
    # the kernels are 0.5.6's: src differs from v0.5.6 only by the `moonshot` feature's accessor
    V056=530ed404a014a414ef0b62adfd947fa14d4533e6
    git cat-file -e $V056^{commit} 2>/dev/null || git fetch -q origin tag v0.5.6 2>/dev/null || true
    changed=$(git diff --name-only $V056 HEAD -- src | sort | tr '\n' ' ')
    [ "$changed" = "src/runs.rs " ] \
      || { echo "bench-moonshot-calibrate: src differs from v0.5.6's beyond the moonshot feature: $changed"; exit 1; }
    git diff $V056 HEAD -- src Cargo.toml > "$O/src-against-v0.5.6.diff"
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    dry="{{DRY}}"
    rounds={{ROUNDS}}
    perf=(--perf)
    if [ -n "$dry" ]; then
      echo "bench-moonshot-calibrate: DRY RUN: untimed, no counters, two rounds; not evidence" | tee "$O/DRY-RUN.txt"
      rounds=2
      perf=()
    else
      command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ] \
        || { echo "bench-moonshot-calibrate: the counters need perf and kernel.perf_event_paranoid 0 or less ($paranoid)"; exit 1; }
      perf --version | tee "$O/perf_version.txt"
      # (every counter checked before anything is built: a name perf refuses stops the run here)
      events=$(python3 -c 'import sys; sys.path.insert(0, "bench/moonshot"); import moonshot; print(",".join(moonshot.PERF_EVENTS))')
      perf stat -x, -e "$events" -- true 2> "$O/perf-preflight.txt" \
        || { cat "$O/perf-preflight.txt"; echo "bench-moonshot-calibrate: perf refuses the counters ($events)"; exit 1; }
    fi
    export RUSTUP_TOOLCHAIN=1.99.1
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-moonshot-calibrate: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    B=$W/build
    MOONSHOT_CANDIDATE=bench/moonshot/candidates/lazy_cells.rs CARGO_TARGET_DIR=$B \
      cargo build -q --release --locked --manifest-path bench/moonshot/Cargo.toml
    git rev-parse HEAD > "$O/commit.txt"
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$B/release/moonshot" docs/journal/2026-11-18-open-return/open_return.rs | tee "$O/binaries.sha256"
    CARGO_TARGET_DIR=$B bash bench/moonshot/corpus.sh "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    # the arms' outputs, once: each byte-exact against libbzip2 (the scorer's gate, quick set)
    for arm in lazy opend open cells; do
      "$B/release/moonshot" check --quick --arm "$arm" --wikidata "$W/wikidata.bz2" | tail -1 | tee -a "$O/gate.jsonl"
    done
    python3 bench/moonshot/moonshot.py sweep --target-dir "$B" --corpus "$W/wikidata-x{{COPIES}}.bz2" \
      --out "$O" --arms lazy,opend,open,cells --workers "{{WORKERS}}" --rounds "$rounds" \
      --settle {{SETTLE}} "${perf[@]}" | tee "$O/sweep.txt" \
      || echo "bench-moonshot-calibrate: the sweep stopped early; runs.jsonl holds what it timed"
    date -u +%FT%TZ > "$O/finished.txt"
    # nothing large left behind: the build and the corpora go; the bundle stays
    rm -rf "$B" "$W/wikidata.bz2" "$W/wikidata-x{{COPIES}}.bz2"
    bash bench/bundle.sh "$O"

# The MTF-into-construction fold's kill test on the i9-10900K (frozen registration:
# docs/journal/2026-11-24-algorithm-level/mtf-fold/registration.md §3, claim mtf-fold-run):
# arms none, F, S, FS at k = 1, 6, 8, 9, 10 and SM, SC at k = 8 on wikidata x4, scanner
# pinned to the fastest calibrated physical core, 100 ms pre-spin, 12 randomised blocks
# (traces in the first 3 capturing A5, A6a, fused A5+A6a, A9, copy_out, ready_bytes hwm,
# and S scan residual), plus ab gen text at k = 1, 8 for non-Open fallback cost.
#   just submit bench-mtf-fold
bench-mtf-fold BLOCKS="12" TRACE_BLOCKS="3" TEXT_BLOCKS="6" COPIES="4" SEED="20261127" TIMEOUT="180":
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/mtf-fold
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec 3>&1 4>&2
    exec > >(tee -a "$O/console.log") 2>&1
    TEE=$!
    echo "bench-mtf-fold (registration.md §3): blocks={{BLOCKS}} trace_blocks={{TRACE_BLOCKS}} text_blocks={{TEXT_BLOCKS}} copies={{COPIES}} seed={{SEED}} at $(git rev-parse HEAD)"
    date -u +%FT%TZ > "$O/started.txt"
    printf 'phase\trc\tstarted\tended\tlast\n' > "$O/phases.tsv"
    FAILED=""
    BIN=$PWD/target/release/examples/mtf_fold
    AB=$PWD/target/release/examples/ab
    corpus=$PWD/corpora/wikidata-sample.bz2
    X4=$W/wikidata-x{{COPIES}}.bz2
    GEN=$W/gen
    TEXT=$GEN/text.bz2
    finish() {
      local rc=$?
      date -u +%FT%TZ > "$O/finished.txt"
      rm -rf "$X4" "$GEN"
      if [ -n "$FAILED" ]; then
        echo "bench-mtf-fold: failed phases:$FAILED"
        [ "$rc" != 0 ] || rc=1
      fi
      exec 1>&3 2>&4
      wait "$TEE" 2>/dev/null || sleep 1
      bash bench/bundle.sh "$O" || { echo "bench-mtf-fold: bench/bundle.sh failed"; rc=1; }
      exit "$rc"
    }
    trap finish EXIT
    phase() {
      local name=$1 needs=$2 n t0 rc last
      shift 2
      t0=$(date -u +%FT%TZ)
      for n in ${needs//,/ }; do
        [ "$n" = - ] && continue
        if ! awk -F'\t' -v n="$n" '$1 == n && $2 == "0" { f = 1 } END { exit !f }' "$O/phases.tsv"; then
          printf '%s\tSKIPPED\t%s\t%s\tneeds %s\n' "$name" "$t0" "$t0" "$n" >> "$O/phases.tsv"
          echo "bench-mtf-fold: phase $name SKIPPED (it needs $n)"
          FAILED="$FAILED $name"
          return 0
        fi
      done
      echo "== $t0 phase $name"
      ( set -euo pipefail; "$@" ) 2>&1 | tee "$O/phase-$name.log"
      rc=${PIPESTATUS[0]}
      last=$(grep . "$O/phase-$name.log" | tail -1 | tr '\t' ' ' | cut -c1-300)
      printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$rc" "$t0" "$(date -u +%FT%TZ)" "$last" >> "$O/phases.tsv"
      if [ "$rc" != 0 ]; then
        echo "bench-mtf-fold: phase $name FAILED (exit $rc): $last; carrying on"
        FAILED="$FAILED $name"
      fi
    }
    checks() {
      [ -z "$(git status --porcelain --untracked-files=no)" ] \
        || { echo "bench-mtf-fold: the checkout has local changes"; exit 1; }
      git rev-parse HEAD > "$O/commit.txt"
      rustc -V | grep -q '^rustc 1\.99\.1 ' \
        || { echo "bench-mtf-fold: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
      { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    }
    build() {
      cargo build -q --release \
        --features "mtf-fold scan-oracle ideal-parts trace phase-counters" \
        --example mtf_fold --example ab --example windows
      sha256sum "$BIN" "$AB" | tee "$O/binaries.sha256"
    }
    inputs() {
      want=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["corpus_sha256"])')
      if [ ! -f "$corpus" ] || [ "$(sha256sum "$corpus" | cut -d' ' -f1)" != "$want" ]; then
        dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
        if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
          git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
            && git archive origin/bench-data "$dir" | tar -x || true
        fi
        python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
        mkdir -p corpora
        python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$corpus"
      fi
      [ "$(sha256sum "$corpus" | cut -d' ' -f1)" = "$want" ] \
        || { echo "bench-mtf-fold: $corpus is not bench/wikidata.json's $want"; exit 1; }
      : > "$X4"
      for i in $(seq {{COPIES}}); do cat "$corpus" >> "$X4"; done
      rm -rf "$GEN"
      "$AB" gen "$GEN" 16
      [ -f "$TEXT" ] || { echo "bench-mtf-fold: $TEXT missing after ab gen"; exit 1; }
      sha256sum "$corpus" "$X4" "$TEXT" | tee "$O/inputs.sha256"
    }
    machine() {
      lscpu > "$O/lscpu.txt"
      lscpu -e > "$O/lscpu-e.txt" || true
      grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" || true
      cat /sys/devices/system/cpu/online > "$O/cpus-online.txt" || true
      for f in scaling_governor scaling_driver energy_performance_preference; do
        echo "$f: $(cat /sys/devices/system/cpu/cpu0/cpufreq/$f 2>/dev/null || echo unreadable)"
      done > "$O/frequency-policy.txt"
      echo "no_turbo: $(cat /sys/devices/system/cpu/intel_pstate/no_turbo 2>/dev/null || echo unreadable), writable: $([ -w /sys/devices/system/cpu/intel_pstate/no_turbo ] && echo yes || echo no)" >> "$O/frequency-policy.txt"
      echo "aslr (randomize_va_space): $(cat /proc/sys/kernel/randomize_va_space 2>/dev/null || echo unreadable)" >> "$O/frequency-policy.txt"
      uname -a > "$O/uname.txt"
      "$AB" env > "$O/env.json"
    }
    cores() {
      cpus=$(python3 -c "import sys; sys.path.insert(0, 'bench'); import mtf_fold as m; print(' '.join(str(c[0]) for c in m.topology('$O/lscpu-e.txt')))")
      { echo "{"; sep=""
        for c in $cpus; do printf '%s"%s": %s\n' "$sep" "$c" "$(taskset -c "$c" "$BIN" --calibrate 200000000 5)"; sep=","; done
        echo "}"; } > "$O/cores.json"
      python3 -m json.tool "$O/cores.json" > /dev/null
    }
    plan() {
      python3 bench/mtf_fold.py plan "$O/lscpu-e.txt" "$O/cores.json" "$O/plan.json" \
        --blocks {{BLOCKS}} --trace-blocks {{TRACE_BLOCKS}} --text-blocks {{TEXT_BLOCKS}}
    }
    drive() {
      python3 bench/mtf_fold.py run "$O/plan.json" --bin "$BIN" --corpus "$X4" \
        --text-corpus "$TEXT" --out "$O" --blocks {{BLOCKS}} \
        --trace-blocks {{TRACE_BLOCKS}} --text-blocks {{TEXT_BLOCKS}} \
        --seed {{SEED}} --timeout {{TIMEOUT}}
    }
    report() {
      date -u +%FT%TZ > "$O/timed.txt"
      python3 bench/mtf_fold.py report "$O/plan.json" "$O/runs.jsonl" \
        --text-runs "$O/text_runs.jsonl" --lscpu "$O/lscpu.txt" --out "$O" \
        --blocks {{BLOCKS}} --trace-blocks {{TRACE_BLOCKS}} \
        | tee "$O/report.txt"
    }
    phase checks   -           checks
    phase build    checks      build
    phase inputs   build       inputs
    phase machine  build       machine
    phase cores    machine     cores
    phase plan     cores       plan
    phase run      plan,inputs drive
    phase report   plan        report

# A6b endpoint hardware validation, frozen in #1053 at faa9df70.
bench-a6b-endpoint:
    #!/usr/bin/env bash
    set -euo pipefail
    W=$PWD/target/a6b-endpoint
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec 3>&1 4>&2
    exec > >(tee -a "$O/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$O/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$O" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/a6b_endpoint.py "$O"

# Frozen keep/revert experiment for #1034 against its first parent (C6).
bench-scanner-coalesced:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/scanner-coalesced"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/scanner_coalesced.py "$out"

# Frozen adoption run for #1117 (fast A2 scanner setup) against its merge base (C6).
bench-scanner-a2-fast:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/scanner-a2-fast"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/scanner_a2_fast.py "$out"

# Frozen adoption run for the three-symbol A3 scanner decode against its master parent (C6;
# docs/journal/2026-11-28-scanner-a3-k3/registration.md).
bench-scanner-a3-k3:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/scanner-a3-k3"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/scanner_a3_k3.py "$out"

# Frozen adoption study: baseline x86-64 + JCC-32B alignment vs default (C6).
bench-jcc-aligned-release:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/jcc-aligned-release"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/jcc_aligned.py "$out"

# Frozen i9-10900K kill test for forward-anchor-lanes, the disjoint-slab walk at v0.5.17 (C1a).
bench-forward-lanes:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/forward-lanes"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/forward_lanes.py run "$out"

# Frozen C6 i9 adoption run for #1238's runs::front_avx2 against its master parent
# (runs-front-i9-rescue; docs/journal/2026-11-28-runs-front-i9/registration.md).
bench-runs-front-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/runs-front-i9"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/runs_front_i9.py run "$out"

# Frozen C1a physical i9 five-factor (S, C, M, R, D) ideal-parts paired screen on the shipped
# 10T unpinned plan (ideal-parts-model-renewal-run;
# docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s6-registration.md).
bench-ideal-screen:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTUP_TOOLCHAIN=1.99.1
    parent="$PWD/target/ideal-screen"
    mkdir -p "$parent"
    out="$parent/run-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir "$out"
    exec 3>&1 4>&2
    exec > >(tee -a "$out/console.log") 2>&1
    logger=$!
    finish() {
      rc=$?
      if [[ ! -s "$out/outcome.txt" ]]; then echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"; fi
      exec 1>&3 2>&4
      wait "$logger" || rc=1
      bash bench/bundle.sh "$out" || rc=1
      exit "$rc"
    }
    trap finish EXIT
    python3 bench/ideal_screen.py run "$out"

# Frozen i9 sustainable-bandwidth calibration (decoder-composition--i9-bandwidth-budget): streaming,
# write-allocate and non-temporal stores, copies and random-line chases at 1-20 threads; a machine
# calibration, decides nothing in production; rule in its README.md.
bench-i9-bandwidth-budget:
    bash research/composition-probes/i9-bandwidth-budget/physical.sh

# Frozen physical i9 screen (decoder-composition--splice-contraction-step, diagnostic only): one-pass
# index-order splice list ranking against the four-lane chase on Open-sized cycles, one pinned core.
bench-splice-contraction-step:
    bash research/composition-probes/splice-contraction-step/physical.sh

# Frozen ColumnDirect C1a physical transfer screen; no production acceptance.
bench-column-direct-transfer:
    bash research/composition-probes/blockpair-fused-open-scan/transfer.sh

# Frozen C1a deferred-OutQ physical comparison; source pins and shipped control included.
bench-outq-init-transfer:
    bash research/composition-probes/zero-outq-forward-dense-anchor/physical.sh

# Frozen C1a paid inline LONG and PackedWord32 physical transfer screen.
bench-packed32-long-transfer:
    bash research/composition-probes/packed32-long-physical-screen/physical.sh

# Frozen derived-column wavefront constructor timing (permutation-constructor-golf--derived-column-wavefront-constructor):
# w5_wavefront_rle_u8 against v4d_endpoint_direct7 and four-lane Open; rule in its registration.md.
bench-derived-wavefront:
    bash research/permutation-constructor-probes/derived-column-wavefront-constructor/physical.sh

# Frozen i9 replication of the interval-cut emitter consumer screen (#2616), diagnostic only;
# rule in research/synthesis/interval-cut-i9-consumer-replication/README.md.
bench-interval-cut-i9:
    bash research/synthesis/interval-cut-i9-consumer-replication/physical.sh
# Frozen i9 replication of the interval-cut emitter consumer screen
# (grothendieckian-synthesis--interval-cut-consumer-i9): does the census-chosen residual table save
# worker walk time over Open's own table at 10T unpinned on Wikidata x4; mechanism only, rule in
# research/synthesis/interval-cut-consumer-i9/README.md.
bench-interval-cut-consumer-i9:
    bash research/synthesis/interval-cut-consumer-i9/physical.sh

# Frozen writer-affine output recycling in the whole-block pool (pooled-buffer-affinity-i9): the
# owner's affinity arm against the current shared-LIFO pool at 8 and 9 workers, wall and
# memory-controller bytes on Wikidata x4; diagnostic, rule in research/pooled-division/buffer-affinity/README.md.
bench-pooled-buffer-affinity:
    bash research/pooled-division/buffer-affinity/physical.sh

# Frozen contention-competitor injection test (decoder-composition--pool-contention-competitor,
# lead 0): the whole-block pool at window 9 alone and with three paced aggressor threads of one
# class (capacity, cold-stream reads, write-allocate output stream) against the default window,
# per-thread part passes H1-H3 on the decoder library at 5ba9b1e5; which competitor raises the
# walk's DRAM stall; diagnostic, rule in research/composition-probes/pool-contention-competitor/README.md.
bench-pool-contention-competitor:
    bash research/composition-probes/pool-contention-competitor/physical.sh

# Frozen i9 hardware counters of MONODROMY 1's Cells step (grothendieckian-synthesis--cells-step-counters,
# swarm task T5 of docs/journal/2026-12-08-routing-and-spelling): is the step instruction-bound or
# latency-bound (IPC, cycles and uops a step, top-down level 1, L1D-miss MLP) at 1 and 10 pinned
# copies, so do Rauzy lanes need SIMD or is overlap enough; diagnostic, rule in
# research/synthesis/cells-step-counters/README.md.
bench-cells-step-counters:
    bash research/synthesis/cells-step-counters/physical.sh

# Frozen i9 paired comparison for T91 canonical rule names at birth in W16 Cells
# (grothendieckian-synthesis--cells-birth-interning, docs/journal/2026-12-08-routing-and-spelling
# 01:26Z & 01:52Z): base vs intern_bw_local, intern_full and bigram_greedy on Wikidata x1 eager
# (196 blocks) at 1 and 10 pinned copies; diagnostic only, rule in
# research/synthesis/cells-birth-interning/README.md.
bench-cells-birth-interning:
    bash research/synthesis/cells-birth-interning/physical.sh

# Frozen combined-dose contention-competitor test (decoder-composition--pool-contention-combined,
# lead 0, follow-up to #2888 UNREPRODUCED): the whole-block pool at window 9 alone, with resident
# capacity (+cap6: 2x3 MiB @ 6.0 GB/s), with the frozen combined stream dose (+read+write: 9.3 +
# 8.7 GB/s), and with capacity + output stream (+cap6+write) against default window 36, per-thread
# part passes H1-H3 on library pin 5ba9b1e5; diagnostic only, rule in
# research/composition-probes/pool-contention-combined/README.md.
bench-pool-contention-combined:
    bash research/composition-probes/pool-contention-combined/physical.sh

# Frozen i9 phase-table benchmark for T97 (decoder-composition--shipped-parallel-phase-table,
# docs/journal/2026-12-08-routing-and-spelling 09:54-10:01Z): full shipped 10-thread parallel
# decoder phase table on Wikidata x4 (serial Huffman scanner separate from worker run formation,
# slot/strip prep, induction, wire, emission/walk, RLE1/CRC, failed-attempt and fallback costs,
# per-block routes and waiting data) plus diagnostic forced-kernel comparisons of #2946 and #2953
# only on routes they actually change; diagnostic only, rule in
# research/composition-probes/shipped-parallel-phase-table/README.md.
bench-shipped-parallel-phase-table:
    bash research/composition-probes/shipped-parallel-phase-table/physical.sh

# Fixed-quantum ordering in the full reader. Atomic diagnostic only.
bench-sentinel-tour-paid:
    bash research/composition-probes/sentinel-tour-paid/physical.sh

# Does returning a slot make earlier worker completion visible?
bench-release-envelope:
    bash research/composition-probes/release-envelope/physical.sh

# T116 stage 3: matched lane widths, with forecasts committed before the holdout.
bench-t116-i9-stage3:
    bash research/composition-probes/t116-i9-stage3-recipe/physical.sh

# Focused single-core i9 PMU measurement of shipped K=4 Open walk L2-miss price a
# (decoder-composition--t116-k4-l2-miss-price-recipe, omitting l1d_pend_miss.pending).
bench-t116-k4-l2-miss-price:
    bash research/composition-probes/t116-k4-l2-miss-price-recipe/physical.sh

# The whole-block pool with OSF against the shipped decoder (decoder-composition--pool-osf-vs-shipped):
# matched corpus sizes, timing boundary, core budget and output contract. Decides the pool's production route.
bench-pool-osf-vs-shipped:
    bash research/composition-probes/pool-osf-vs-shipped/physical.sh

# The public in-memory reader (BzReader::parallel_in_memory: the whole-block pool's blocks lent at
# the measured cell) against the shipped reader, Read and BufRead (decoder-composition--pool-lent-bzreader).
bench-pool-lent-bzreader:
    bash research/composition-probes/pool-lent-bzreader/physical.sh

# OSF (src port) x incremental discovery inside the fully paid pool. Atomic diagnostic.
bench-osf-pshl-composed:
    bash research/composition-probes/osf-production-port/composed/physical.sh

# Flat/Tour compositions head to head inside the fully paid pool (PSHL). Atomic diagnostic.
bench-pshl-flat-tour-i9:
    bash research/composition-probes/pshl-flat-tour-i9/physical.sh

# Atomic diagnostic of ordered lending from supplied run-colour excursions.
bench-island-loans-i9:
    bash research/composition-probes/island-loans-i9/physical.sh

# Does recorded symbol availability expose earlier ordered completion?
bench-tour-release:
    bash research/composition-probes/tour-release/physical.sh

# Validate the carried LF experiment's source trees and four-arm decoder grid.
validate-bench-deferred-lf-origin-i9:
    python3 -B research/composition-probes/deferred-lf-origin/dry_run.py

# Supplied spelling under two cut policies, including the real borrower.
bench-deferred-placement:
    bash research/composition-probes/deferred-placement/physical.sh

# Frozen physical comparison of the compact flat src port inside the fully paid pool
# (decoder-composition--compact-flat-production-port): the pin's pool with and without the
# `compact-flat` feature at 9, 4 and 1 workers, v0.5.24's pool (PSHL), the stream decoder, and
# text/runs/records guards; wall, process CPU, timed peak RSS and memory-controller bytes.
# Registration and frozen rule: research/composition-probes/compact-flat-production-port/README.md
bench-compact-flat-pshl-i9:
    bash research/composition-probes/compact-flat-production-port/physical.sh

# Check the two compiled readers and both grids of the LF distance experiment.
validate-bench-lf-stop-distance-i9:
    python3 -B research/composition-probes/lf-stop-distance/validate.py

# Atomic pool diagnostic for decoder-composition--pool-ideal-delivery.
# The interactions include emission and lending, with independently built paid controls.
bench-pool-ideal-delivery:
    bash research/composition-probes/pool-ideal-delivery/physical.sh

# Check the default stock and recency reader binaries on both registered grids.
validate-bench-recency-buckets-i9:
    python3 -B research/composition-probes/recency-buckets/validate.py

# Both batch plans and compiled arms of the prefix-budget placement comparison.
validate-bench-prefix-budget-placement-i9:
    python3 -B research/composition-probes/prefix-budget-placement/validate.py

# Both batch plans and compiled arms of the direct-spell + fused CLMUL settlement comparison.
validate-bench-direct-spell-fused-clmul-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    # Spent once the candidate is in src (its production port): the overlay no longer applies, and
    # the screen's evidence was taken at its ready pin.
    if ! git apply --check research/composition-probes/direct-spell-fused-clmul-settlement/candidate.patch 2>/dev/null \
       && grep -q 'fn spell_codes_until_long' src/open/out_tail_tour.rs; then
      echo "validate-bench-direct-spell-fused-clmul-i9: the candidate is already in src; the screen ran at its ready pin"
      exit 0
    fi
    python3 -B research/composition-probes/direct-spell-fused-clmul-settlement/validate.py

# The exact queued historical comparisons (args=NEW,OLD): each release is resolved to the
# commit its queue row pins, built, and planned by the code the recipe runs, the older
# release's own driver included (bench/release_plan_validate.py). Test CI runs these once
# for every queue row; the workstation admits only those argument sets.
validate-bench-release-scaling NEW OLD:
    python3 bench/release_plan_validate.py bench-release-scaling mibz2 {{NEW}} {{OLD}}

validate-bench-release-decode-parallel NEW OLD:
    python3 bench/release_plan_validate.py bench-release-decode-parallel mibz2-whole {{NEW}} {{OLD}}

validate-bench-release-decode-parallel-x4 NEW OLD:
    python3 bench/release_plan_validate.py bench-release-decode-parallel-x4 mibz2-whole {{NEW}} {{OLD}}

validate-bench-release-decode-parallel-guards NEW OLD:
    python3 bench/release_plan_validate.py bench-release-decode-parallel-guards mibz2-whole {{NEW}} {{OLD}}

# The in-memory History run (args=RELEASE): one release, so no pair to plan. The queue row must
# pin RELEASE (refs=) and the tag must resolve to that commit; the release's own ab (or, before
# the in-memory arms, this commit's harness, as the recipe does) is built there and plans the
# recipe's four arms. Required since the recipe's settle-policy change (ab_recipe_ci.py).
validate-bench-release-in-memory RELEASE:
    #!/usr/bin/env bash
    set -euo pipefail
    commit=$(python3 -c 'import sys; from pathlib import Path; sys.path.insert(0, "bench"); import release_plan_validate as v; rows = [r for a, r in v.queue_rows(Path("bench/workstation-queue.txt").read_text(), "bench-release-in-memory") if a == sys.argv[1]]; assert len(rows) == 1, f"bench-release-in-memory: {len(rows)} queue rows with args={sys.argv[1]}"; pin = rows[0].get(sys.argv[1], ""); assert len(pin) == 40, f"bench-release-in-memory: the row does not pin {sys.argv[1]} (refs=)"; got = v.resolve(Path("."), sys.argv[1]); assert got == pin, f"{sys.argv[1]} is {got}, the queue row pins {pin}"; print(pin)' "{{RELEASE}}")
    harness=$(git rev-parse HEAD)
    T=$(mktemp -d)
    trap 'git worktree remove --force "$T/build" 2>/dev/null || true; rm -rf "$T"' EXIT
    git worktree add -q --detach "$T/build" "$commit"
    if ! grep -q '"mibz2-inmem"' "$T/build/examples/ab.rs"; then
      git show "$harness:examples/ab.rs" > "$T/build/examples/ab.rs"
    fi
    grep -q 'fn parallel_in_memory' "$T/build/src/read.rs" || { echo "bench-release-in-memory: {{RELEASE}} has no BzReader::parallel_in_memory (before 0.5.27)"; exit 1; }
    (cd "$T/build" && RUSTUP_TOOLCHAIN=1.99.1 cargo build -q --release --example ab)
    AB=$T/build/target/release/examples/ab
    python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads 1,2,4,8,10 >/dev/null
    "$AB" validate --arms mibz2-inmem,mibz2-inmem-lent,mibz2-mem,mibz2-mem-lent

# The pre-merge screen runs the guards recipe on this checkout, which no queue row can name as a
# release argument; what can be checked in CI is the baseline pin and the guard corpora's presence.
validate-bench-qbase-production-screen:
    #!/usr/bin/env bash
    set -euo pipefail
    git fetch -q origin '+refs/tags/v*:refs/tags/v*' 2>/dev/null || true
    if git rev-parse --verify -q 'v0.5.32^{commit}' >/dev/null; then
      [ "$(git rev-parse --verify 'v0.5.32^{commit}')" = 5d90372e61ac18445aeae3bed08ead16aebf898e ]
    fi
    for f in research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 \
             research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2 \
             research/pooled-division/corpora/random.bz2; do
      [ -f "$f" ] || { echo "validate-bench-qbase-production-screen: $f is missing"; exit 1; }
    done

# Both batch plans and all four compiled arms of the B3_movups x #3528 direct placement comparison.
validate-bench-cross-stage-spell-direct-i9:
    python3 -B research/composition-probes/cross-stage-whole-output-survival/validate.py

# All four batch plans and all eight compiled arms of the interval-RLE1 + tile-CRC + wide-spell comparison.
validate-bench-interval-rle1-tilecrc-i9:
    python3 -B research/composition-probes/interval-rle1-tilecrc-production/validate.py

# Both batch plans and all four compiled arms of the PackedQuantumV4 + UninitOut + SelfDesc16 + ord_regw_pre comparison.
validate-bench-packed-quantum-uninit-spell-i9:
    python3 -B research/composition-probes/packed-quantum-uninit-spell/validate.py

# Both batch plans and all four compiled arms of the Q3 deferred interval tour comparison.
validate-bench-deferred-interval-tour-i9:
    python3 -B research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/validate.py

# Both batch plans, the scorer's tests and a byte-exact staged-child smoke per arm of the
# shipped direct route with and without allocator huge-page advice (decoder-composition--whole-output-page-provisioning).
validate-bench-direct-output-hugetlb-i9:
    python3 -B research/composition-probes/whole-output-page-provisioning/direct/validate.py

# Both batch plans, all three compiled binaries, and end-to-end scorer smoke of the #3503 project qualification.
validate-bench-project-rle1-crc-direct-i9:
    python3 -B research/composition-probes/project-rle1-crc-direct-i9/validate.py

# The public validator exercises the complete default grid without opening a corpus.
validate-bench-recalibrate-0533:
    just bench-recalibrate-0533 4 12 12 0.25 2 5 validate

# Pre-release §5c worker-count recalibration for 0.5.33 on the candidate (Qbase deferred interval tour on the direct contiguous route, #3612),
# decoder pin the master commit that contains them (docs/journal/2026-12-17-recalibration-0533-registration.md): pinned (4, 6, 8, 10) and
# unpinned (4, 6, 8, 10, 12, 16, 20) against the shipped trims (including journal §76's
# unpinned 8/32 from 10 threads), 2 s settle wherever no spinner holds the package awake.
bench-recalibrate-0533 COPIES="4" ROUNDS="12" ROUNDS_P8="12" SETTLE="0.25" SETTLE_HI="2" REPS="5" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b
    W=$PWD/target/recalibrate-0533
    dry="{{DRY}}"
    # (validate checks the planned grid only; the pin and the input digest are identity checks of the
    # real run, which cannot hold on a tree that has not yet merged the candidate)
    [ "$dry" = validate ] || [ "$PIN" != PENDING ] || { echo "bench-recalibrate-0533: the decoder pin is not set yet"; exit 1; }
    export RUSTUP_TOOLCHAIN=1.99.1
    AB=$PWD/target/release/examples/ab
    # The CI checkout can be shallow. Freeze the tree entries from PIN as
    # well as the full candidate comparison below on the workstation.
    inputs=(src Cargo.toml Cargo.lock .github/ci_scope.py)
    digest=$(git ls-tree HEAD -- "${inputs[@]}" | sha256sum | cut -d' ' -f1)
    if [ "$dry" != validate ]; then
      [ "$digest" = 96a933e27640be281d3e6b9269e06eceefd52445fac9d9c5e553506bf290003b ] \
        && git diff --quiet HEAD -- "${inputs[@]}" \
        || { echo "bench-recalibrate-0533: candidate input mismatch at $PIN" >&2; exit 1; }
    fi
    arms="mibz2-occ-2-8 mibz2-occ-3-12 mibz2-occ-4-16 mibz2-occ-5-20 mibz2-occ-6-24 mibz2-occ-7-28 mibz2-occ-8-32 mibz2-occ-9-27 mibz2-occ-9-36 mibz2-occ-10-40 mibz2-occ-10-48 mibz2-occ-10-64 mibz2-inmem mibz2-mem mibz2-occ-10-80 mibz2-oce-2-8 mibz2-oce-3-12 mibz2-oce-4-16 mibz2-oce-5-20 mibz2-oce-6-24"
    dram_specs=("u:10:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40" \
                  "u:20:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-10-40,mibz2-occ-10-80" \
                  "u:6:mibz2-occ-6-24:mibz2-oce-6-24" \
                  "p:4:mibz2-occ-3-12:mibz2-oce-3-12")
    # pinned, one CPU a core: one `ab run` a count, its own arms alone (the shipped trim first);
    # the spinner held on a free core where there is one (4, 6 and 8 threads); at 10, with no
    # spinner, settle SETTLE_HI (2 s)
    hold=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { hold=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    # Pass "validate" for the same grid with no child, corpus or row file.
    grid() {
      local t spec r st
      for spec in "10:mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "8:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-occ-7-28,mibz2-occ-8-32" \
                  "6:mibz2-occ-5-20,mibz2-occ-4-16,mibz2-occ-6-24,mibz2-oce-6-24" \
                  "4:mibz2-occ-3-12,mibz2-occ-2-8,mibz2-occ-4-16,mibz2-oce-3-12"; do
        t=${spec%%:*}; r={{ROUNDS}}; [ "$t" = 8 ] && r={{ROUNDS_P8}}
        st={{SETTLE}}; [ "$t" = 10 ] && st={{SETTLE_HI}}
        echo "pinned at $t threads, $r rounds, settle $st s: ${spec#*:}"
        "$AB" "$@" run "$O/pinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds "$r" \
          --settle "$st" --spread "${hold[@]}" "${files[@]}" || return
      done
      # unpinned, every online CPU, no spinner; settle SETTLE_HI (2 s) at EVERY count so slow
      # clock mode (b) hysteresis is excluded (RELEASING.md §5.4). Shipped unpinned trim from
      # 10 threads is lazy 8/32 (UNPINNED_FROM_TEN = 8, journal §76), listed first.
      for spec in "10:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "12:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-48,mibz2-occ-9-27" \
                  "16:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-64,mibz2-occ-9-27" \
                  "20:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-80,mibz2-occ-9-27" \
                  "8:mibz2-occ-8-32,mibz2-occ-7-28" \
                  "6:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-oce-6-24" \
                  "4:mibz2-occ-4-16,mibz2-occ-3-12,mibz2-oce-4-16"; do
        t=${spec%%:*}; st={{SETTLE_HI}}
        echo "unpinned at $t threads, {{ROUNDS}} rounds, settle $st s: ${spec#*:}"
        "$AB" "$@" run "$O/unpinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds {{ROUNDS}} \
          --settle "$st" --unpinned "${files[@]}" || return
      done
      # the guarded architecture choice (RELEASING §5c.2): the public in-memory reader's pool dispatch
      # from ten threads unpinned (#3317, now BzReader::parallel_in_memory), the shipped dispatch
      # (mibz2-inmem) against its forced stream path over the same bytes (mibz2-mem)
      for t in 10 12 16 20; do
        echo "dispatch, unpinned at $t threads, {{ROUNDS}} rounds, settle {{SETTLE_HI}} s: mibz2-inmem,mibz2-mem"
        "$AB" "$@" run "$O/dispatch.jsonl" --arms mibz2-inmem,mibz2-mem --threads "$t" --rounds {{ROUNDS}} \
          --settle {{SETTLE_HI}} --unpinned "${files[@]}" || return
      done
    }
    validate_plan() {
      local spec place t ref cands
      grid validate || return
      "$AB" validate --arms "${arms// /,}" || return
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        "$AB" validate --arms "$ref,$cands" || return
      done
    }
    if [ "$dry" = validate ]; then
      cargo build -q --release --locked --target-dir "$PWD/target" --example ab
      O=$W/validation
      files=("$W/wikidata-x{{COPIES}}.bz2" "$O/text.bz2" "$O/random.bz2")
      validate_plan
      exit 0
    fi
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-recalibrate-0533 (docs/journal/2026-12-17-recalibration-0533-registration.md): 0.5.33 §5c worker-count recalibration on ${PIN:0:8}'s decoder at $(git rev-parse HEAD), pinned at 4, 6, 8 and 10 threads and unpinned at 4, 6, 8, 10, 12, 16 and 20, the shipped trim against its neighbours, the untrimmed plan and the other kernel, on {{COPIES}} copies of the Wikidata sample, text and random, {{ROUNDS}} paired rounds ({{ROUNDS_P8}} pinned at 8), settle {{SETTLE}} s where a spinner holds the package awake (pinned 4/6/8) and {{SETTLE_HI}} s at pinned 10 and every unpinned count; then the memory controller, {{REPS}} reps"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-recalibrate-0533: the checkout has local changes"; exit 1; }
    [ -z "$dry" ] || echo "bench-recalibrate-0533: DRY RUN: the untimed preflight; no timing kept; not evidence" | tee "$O/DRY-RUN.txt"
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin master 2>/dev/null || true
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin $PIN 2>/dev/null || true
    git diff --quiet $PIN HEAD -- src Cargo.toml Cargo.lock .github/ci_scope.py \
      || { echo "bench-recalibrate-0533: src, Cargo.toml, Cargo.lock or .github/ci_scope.py differs from ${PIN:0:8}'s"; exit 1; }
    echo "src, Cargo.toml, Cargo.lock and .github/ci_scope.py: $PIN's" | tee "$O/pin.txt"
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-recalibrate-0533: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example ab --example windows
    git rev-parse HEAD > "$O/commit.txt"
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    # the guards, generated afresh for this run (text comes from the pinned tag's source tree)
    G=$W/gen-${O##*/}
    mkdir "$G"
    "$AB" gen "$G" 16 >/dev/null
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    files=("$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2")
    validate_plan | tee "$O/plan.txt"
    if [ -n "$dry" ]; then
      for f in "${files[@]}"; do
        for arm in $arms; do
          printf '%s %s ' "$(basename "$f")" "$arm"
          AB_SHA256=1 "$AB" child "$arm" 4 "$f" | tail -1 | python3 -c 'import json,sys
    r = json.load(sys.stdin)
    if r.get("err") or not r["out"] or not r["sha256"]:
        sys.exit(f"failed child: {r}")
    print(r["out"], r["sha256"])'
        done
      done | tee "$O/untimed-check.txt"
      python3 - "$O/untimed-check.txt" $arms <<'PY' | tee -a "$O/untimed-check.txt"
    import sys
    outs = {}
    for line in open(sys.argv[1]):
        corpus, arm, size, digest = line.split()
        seen = outs.setdefault(corpus, {})
        if arm in seen:
            raise SystemExit(f"duplicate row: {corpus} {arm}")
        seen[arm] = (size, digest)
    for corpus, rows in outs.items():
        if set(rows) != set(sys.argv[2:]) or len(set(rows.values())) != 1:
            raise SystemExit(f"missing or unequal outputs: {corpus} {rows}")
    if len(outs) != 3:
        raise SystemExit(f"missing corpus: {list(outs)}")
    print("every arm's output the same on every corpus")
    PY
      python3 bench/test_two_arm.py | tail -1 | tee "$O/scorer-checks.txt"
      cargo test -q --release --test recalibrate_arms 2>&1 | tail -3 | tee "$O/arm-checks.txt"
      date -u +%FT%TZ > "$O/finished.txt"
      bash bench/bundle.sh "$O"
      exit 0
    fi
    grid
    date -u +%FT%TZ > "$O/timed.txt"
    # each placement one Holm family at α 0.025: pinned, 14 cells
    python3 bench/two_arm.py "$O/pinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,8,6,4 \
      --hold-max-threads "$hold_max" --rounds-at 8={{ROUNDS_P8}} \
      --ref-at mibz2-occ-7-28=10 --ref-at mibz2-occ-6-24=8 --ref-at mibz2-occ-5-20=6 --ref-at mibz2-occ-3-12=4 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10,6 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,8 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=8 \
      --cand mibz2-occ-4-16 --judge-at mibz2-occ-4-16=6,4 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-2-8 --judge-at mibz2-occ-2-8=4 \
      --cand mibz2-oce-3-12 --judge-at mibz2-oce-3-12=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/pinned-verdict.txt" \
      || echo "bench-recalibrate-0533: the pinned family is VOID (pinned-verdict.txt says why); the bundle is kept"
    # unpinned, 25 cells against shipped lazy 8/32 at 8, 10, 12, 16 and 20 threads
    python3 bench/two_arm.py "$O/unpinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,12,16,20,8,6,4 \
      --hold-max-threads 0 --unpinned \
      --ref-at mibz2-occ-8-32=8,10,12,16,20 --ref-at mibz2-occ-6-24=6 --ref-at mibz2-occ-4-16=4 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8,10,12,16,20 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10,12,16,20 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10,12,16,20 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10,12,16,20 \
      --cand mibz2-occ-10-48 --judge-at mibz2-occ-10-48=12 \
      --cand mibz2-occ-10-64 --judge-at mibz2-occ-10-64=16 \
      --cand mibz2-occ-10-80 --judge-at mibz2-occ-10-80=20 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=6 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-3-12 --judge-at mibz2-occ-3-12=4 \
      --cand mibz2-oce-4-16 --judge-at mibz2-oce-4-16=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-10-48/mibz2-occ-10-40 --pair mibz2-occ-10-64/mibz2-occ-10-40 \
      --pair mibz2-occ-10-80/mibz2-occ-10-40 --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/unpinned-verdict.txt" \
      || echo "bench-recalibrate-0533: the unpinned family is VOID (unpinned-verdict.txt says why); the bundle is kept"
    # the dispatch, one Holm family at α 0.025: 4 cells, shipped dispatch against the forced stream path
    python3 bench/two_arm.py "$O/dispatch.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem --judge-at mibz2-mem=10,12,16,20 \
      | tee "$O/dispatch-verdict.txt" \
      || echo "bench-recalibrate-0533: the dispatch family is VOID (dispatch-verdict.txt says why); the bundle is kept"
    # DRAM diagnostic (decides nothing): system-wide IMC when perf_event_paranoid <= 0
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ]; then
      perf --version | tee "$O/perf_version.txt"
      : > "$O/dram.txt"
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        IFS=, read -ra cs <<< "$cands"
        un=(); [ "$place" = u ] && un=(--unpinned)
        f="$O/dram-$place$t.jsonl"
        if python3 bench/counters.py run --ab "$AB" --arm "$ref" $(printf -- '--arm %s ' "${cs[@]}") --events imc \
            "${un[@]}" --threads "$t" --reps {{REPS}} --file "$W/wikidata-x{{COPIES}}.bz2" --out "$f"; then
          for c in "${cs[@]}"; do
            echo "== $([ "$place" = u ] && echo unpinned || echo pinned) at $t threads: $c against $ref" | tee -a "$O/dram.txt"
            python3 bench/counters.py report "$f" --ref "$ref" --cand "$c" --events imc \
              --threads "$t" --reps {{REPS}} | tee -a "$O/dram.txt" \
              || echo "bench-recalibrate-0533: the DRAM diagnostic for $c at $t is VOID (dram.txt says why); the verdicts stand" | tee -a "$O/dram.txt"
          done
        else
          echo "bench-recalibrate-0533: the DRAM diagnostic at $place$t failed to count; the verdicts stand" | tee -a "$O/dram.txt"
        fi
      done
    else
      echo "bench-recalibrate-0533: the DRAM diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 0); the verdicts stand" | tee "$O/dram.txt"
    fi
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"

# The public validator exercises the complete default grid without opening a corpus.
validate-bench-recalibrate-0534:
    just bench-recalibrate-0534 4 12 12 5 validate

# Pre-release §5c worker-count recalibration for 0.5.34 on the candidate (V6b Narrow elimination #3781, general dispatch #3714,
# par_fused in-memory default #3801), decoder pin the master commit that contains them (docs/journal/2026-12-20-recalibration-0534-registration.md): pinned (4, 6, 8, 10) and
# unpinned (4, 6, 8, 10, 12, 16, 20) against the shipped trims (including journal §76's
# unpinned 8/32 from 10 threads); every settle from bench/settle_policy.json, by family.
bench-recalibrate-0534 COPIES="4" ROUNDS="12" ROUNDS_P8="12" REPS="5" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b
    W=$PWD/target/recalibrate-0534
    dry="{{DRY}}"
    # (validate checks the planned grid only; the pin and the input digest are identity checks of the
    # real run, which cannot hold on a tree that has not yet merged the candidate)
    [ "$dry" = validate ] || [ "$PIN" != PENDING ] || { echo "bench-recalibrate-0534: the decoder pin is not set yet"; exit 1; }
    export RUSTUP_TOOLCHAIN=1.99.1
    # The decoder is PIN's, built in its own worktree under this commit's harness and arm
    # tests (examples/ab.rs, tests/recalibrate_arms.rs), so nothing on master after the pin, a
    # test fix included, reaches what is measured. PIN's tree entries are frozen by digest.
    SW=$W/cand
    AB=$SW/target/release/examples/ab
    inputs=(src Cargo.toml Cargo.lock .github/ci_scope.py)
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      [ "$(git ls-tree "$PIN" -- "${inputs[@]}" | sha256sum | cut -d' ' -f1)" = 4c5bea2048e2b3bdd92eff294d00ed0d5273651a1195a00beae9e74a4f2ed7d0 ] \
        || { echo "bench-recalibrate-0534: candidate input mismatch at $PIN" >&2; return 1; }
      mkdir -p "$W"
      if [ -d "$SW" ] && [ ! -e "$SW/.git" ]; then rm -rf "$SW"; fi
      if [ -d "$SW" ]; then
        [ "$(git -C "$SW" rev-parse HEAD)" = "$PIN" ] || { echo "bench-recalibrate-0534: $SW is not at $PIN"; return 1; }
      else
        git worktree add -q --detach "$SW" "$PIN"
      fi
      git -C "$SW" checkout -q "$PIN" -- examples/ab.rs tests/recalibrate_arms.rs
      git -C "$SW" diff --quiet "$PIN" -- "${inputs[@]}" \
        || { echo "bench-recalibrate-0534: the candidate worktree's inputs differ from $PIN"; return 1; }
      cp examples/ab.rs "$SW/examples/ab.rs"
      cp tests/recalibrate_arms.rs "$SW/tests/recalibrate_arms.rs"
      (cd "$SW" && cargo build -q --locked --release --example ab)
    }
    arms="mibz2-occ-2-8 mibz2-occ-3-12 mibz2-occ-4-16 mibz2-occ-5-20 mibz2-occ-6-24 mibz2-occ-7-28 mibz2-occ-8-32 mibz2-occ-9-27 mibz2-occ-9-36 mibz2-occ-10-40 mibz2-occ-10-48 mibz2-occ-10-64 mibz2-inmem mibz2-mem mibz2-occ-10-80 mibz2-oce-2-8 mibz2-oce-3-12 mibz2-oce-4-16 mibz2-oce-5-20 mibz2-oce-6-24"
    dram_specs=("u:10:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40" \
                  "u:20:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-10-40,mibz2-occ-10-80" \
                  "u:6:mibz2-occ-6-24:mibz2-oce-6-24" \
                  "p:4:mibz2-occ-3-12:mibz2-oce-3-12")
    # pinned, one CPU a core: one `ab run` a count, its own arms alone (the shipped trim first);
    # the spinner held on a free core where there is one (4, 6 and 8 threads); at 10, with no
    # spinner; each settle from bench/settle_policy.json's pinned family
    hold=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { hold=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    # Pass "validate" for the same grid with no child, corpus or row file.
    grid() {
      local t spec r
      # the settle before each run, from bench/settle_policy.json (its pinned and unpinned
      # families; nothing for a driver without the windowed gate, which keeps ab's 2 s)
      local -a pset uset
      mapfile -t pset < <(python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads 4,6,8,10)
      mapfile -t uset < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20)
      for spec in "10:mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "8:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-occ-7-28,mibz2-occ-8-32" \
                  "6:mibz2-occ-5-20,mibz2-occ-4-16,mibz2-occ-6-24,mibz2-oce-6-24" \
                  "4:mibz2-occ-3-12,mibz2-occ-2-8,mibz2-occ-4-16,mibz2-oce-3-12"; do
        t=${spec%%:*}; r={{ROUNDS}}; [ "$t" = 8 ] && r={{ROUNDS_P8}}
        echo "pinned at $t threads, $r rounds, settle ${pset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/pinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds "$r" \
          "${pset[@]}" --spread "${hold[@]}" "${files[@]}" || return
      done
      # unpinned, every online CPU, no spinner; the unpinned family's settle at EVERY count so slow
      # clock mode (b) hysteresis is excluded (RELEASING.md §5.4). Shipped unpinned trim from
      # 10 threads is lazy 8/32 (UNPINNED_FROM_TEN = 8, journal §76), listed first.
      for spec in "10:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "12:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-48,mibz2-occ-9-27" \
                  "16:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-64,mibz2-occ-9-27" \
                  "20:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-80,mibz2-occ-9-27" \
                  "8:mibz2-occ-8-32,mibz2-occ-7-28" \
                  "6:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-oce-6-24" \
                  "4:mibz2-occ-4-16,mibz2-occ-3-12,mibz2-oce-4-16"; do
        t=${spec%%:*}
        echo "unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/unpinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
      # the guarded architecture choice (RELEASING §5c.2): the public in-memory reader's pool dispatch
      # from ten threads unpinned (#3317, now BzReader::parallel_in_memory), the shipped dispatch
      # (mibz2-inmem) against its forced stream path over the same bytes (mibz2-mem)
      for t in 10 12 16 20; do
        echo "dispatch, unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: mibz2-inmem,mibz2-mem"
        "$AB" "$@" run "$O/dispatch.jsonl" --arms mibz2-inmem,mibz2-mem --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
    }
    validate_plan() {
      local spec place t ref cands
      grid validate || return
      "$AB" validate --arms "${arms// /,}" || return
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        "$AB" validate --arms "$ref,$cands" || return
      done
    }
    if [ "$dry" = validate ]; then
      cand_build
      O=$W/validation
      files=("$W/wikidata-x{{COPIES}}.bz2" "$O/text.bz2" "$O/random.bz2")
      validate_plan
      exit 0
    fi
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-recalibrate-0534 (docs/journal/2026-12-20-recalibration-0534-registration.md): 0.5.34 §5c worker-count recalibration on ${PIN:0:8}'s decoder at $(git rev-parse HEAD), pinned at 4, 6, 8 and 10 threads and unpinned at 4, 6, 8, 10, 12, 16 and 20, the shipped trim against its neighbours, the untrimmed plan and the other kernel, on {{COPIES}} copies of the Wikidata sample, text and random, {{ROUNDS}} paired rounds ({{ROUNDS_P8}} pinned at 8), each settle from bench/settle_policy.json; then the memory controller, {{REPS}} reps"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-recalibrate-0534: the checkout has local changes"; exit 1; }
    [ -z "$dry" ] || echo "bench-recalibrate-0534: DRY RUN: the untimed preflight; no timing kept; not evidence" | tee "$O/DRY-RUN.txt"
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin master 2>/dev/null || true
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-recalibrate-0534: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "src, Cargo.toml, Cargo.lock and .github/ci_scope.py: $PIN's (worktree $SW)" | tee "$O/pin.txt"
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$SW/examples/ab.rs" > "$O/harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    # the guards, generated afresh for this run (text comes from the pinned tag's source tree)
    G=$W/gen-${O##*/}
    mkdir "$G"
    "$AB" gen "$G" 16 >/dev/null
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    files=("$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2")
    validate_plan | tee "$O/plan.txt"
    if [ -n "$dry" ]; then
      for f in "${files[@]}"; do
        for arm in $arms; do
          printf '%s %s ' "$(basename "$f")" "$arm"
          AB_SHA256=1 "$AB" child "$arm" 4 "$f" | tail -1 | python3 -c 'import json,sys
    r = json.load(sys.stdin)
    if r.get("err") or not r["out"] or not r["sha256"]:
        sys.exit(f"failed child: {r}")
    print(r["out"], r["sha256"])'
        done
      done | tee "$O/untimed-check.txt"
      python3 - "$O/untimed-check.txt" $arms <<'PY' | tee -a "$O/untimed-check.txt"
    import sys
    outs = {}
    for line in open(sys.argv[1]):
        corpus, arm, size, digest = line.split()
        seen = outs.setdefault(corpus, {})
        if arm in seen:
            raise SystemExit(f"duplicate row: {corpus} {arm}")
        seen[arm] = (size, digest)
    for corpus, rows in outs.items():
        if set(rows) != set(sys.argv[2:]) or len(set(rows.values())) != 1:
            raise SystemExit(f"missing or unequal outputs: {corpus} {rows}")
    if len(outs) != 3:
        raise SystemExit(f"missing corpus: {list(outs)}")
    print("every arm's output the same on every corpus")
    PY
      python3 bench/test_two_arm.py | tail -1 | tee "$O/scorer-checks.txt"
      (cd "$SW" && cargo test -q --release --test recalibrate_arms) 2>&1 | tail -3 | tee "$O/arm-checks.txt"
      date -u +%FT%TZ > "$O/finished.txt"
      bash bench/bundle.sh "$O"
      exit 0
    fi
    { python3 bench/settle_policy.py describe --driver "$AB" --family pinned --threads 4,6,8,10; python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20; } | tee "$O/settle.txt"
    grid
    date -u +%FT%TZ > "$O/timed.txt"
    # each placement one Holm family at α 0.025: pinned, 14 cells
    python3 bench/two_arm.py "$O/pinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,8,6,4 \
      --hold-max-threads "$hold_max" --rounds-at 8={{ROUNDS_P8}} \
      --ref-at mibz2-occ-7-28=10 --ref-at mibz2-occ-6-24=8 --ref-at mibz2-occ-5-20=6 --ref-at mibz2-occ-3-12=4 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10,6 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,8 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=8 \
      --cand mibz2-occ-4-16 --judge-at mibz2-occ-4-16=6,4 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-2-8 --judge-at mibz2-occ-2-8=4 \
      --cand mibz2-oce-3-12 --judge-at mibz2-oce-3-12=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/pinned-verdict.txt" \
      || echo "bench-recalibrate-0534: the pinned family is VOID (pinned-verdict.txt says why); the bundle is kept"
    # unpinned, 25 cells against shipped lazy 8/32 at 8, 10, 12, 16 and 20 threads
    python3 bench/two_arm.py "$O/unpinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,12,16,20,8,6,4 \
      --hold-max-threads 0 --unpinned \
      --ref-at mibz2-occ-8-32=8,10,12,16,20 --ref-at mibz2-occ-6-24=6 --ref-at mibz2-occ-4-16=4 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8,10,12,16,20 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10,12,16,20 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10,12,16,20 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10,12,16,20 \
      --cand mibz2-occ-10-48 --judge-at mibz2-occ-10-48=12 \
      --cand mibz2-occ-10-64 --judge-at mibz2-occ-10-64=16 \
      --cand mibz2-occ-10-80 --judge-at mibz2-occ-10-80=20 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=6 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-3-12 --judge-at mibz2-occ-3-12=4 \
      --cand mibz2-oce-4-16 --judge-at mibz2-oce-4-16=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-10-48/mibz2-occ-10-40 --pair mibz2-occ-10-64/mibz2-occ-10-40 \
      --pair mibz2-occ-10-80/mibz2-occ-10-40 --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/unpinned-verdict.txt" \
      || echo "bench-recalibrate-0534: the unpinned family is VOID (unpinned-verdict.txt says why); the bundle is kept"
    # the dispatch, one Holm family at α 0.025: 4 cells, shipped dispatch against the forced stream path
    python3 bench/two_arm.py "$O/dispatch.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem --judge-at mibz2-mem=10,12,16,20 \
      | tee "$O/dispatch-verdict.txt" \
      || echo "bench-recalibrate-0534: the dispatch family is VOID (dispatch-verdict.txt says why); the bundle is kept"
    # DRAM diagnostic (decides nothing): system-wide IMC when perf_event_paranoid <= 0
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ]; then
      perf --version | tee "$O/perf_version.txt"
      : > "$O/dram.txt"
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        IFS=, read -ra cs <<< "$cands"
        un=(); [ "$place" = u ] && un=(--unpinned)
        f="$O/dram-$place$t.jsonl"
        if python3 bench/counters.py run --ab "$AB" --arm "$ref" $(printf -- '--arm %s ' "${cs[@]}") --events imc \
            "${un[@]}" --threads "$t" --reps {{REPS}} --file "$W/wikidata-x{{COPIES}}.bz2" --out "$f"; then
          for c in "${cs[@]}"; do
            echo "== $([ "$place" = u ] && echo unpinned || echo pinned) at $t threads: $c against $ref" | tee -a "$O/dram.txt"
            python3 bench/counters.py report "$f" --ref "$ref" --cand "$c" --events imc \
              --threads "$t" --reps {{REPS}} | tee -a "$O/dram.txt" \
              || echo "bench-recalibrate-0534: the DRAM diagnostic for $c at $t is VOID (dram.txt says why); the verdicts stand" | tee -a "$O/dram.txt"
          done
        else
          echo "bench-recalibrate-0534: the DRAM diagnostic at $place$t failed to count; the verdicts stand" | tee -a "$O/dram.txt"
        fi
      done
    else
      echo "bench-recalibrate-0534: the DRAM diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 0); the verdicts stand" | tee "$O/dram.txt"
    fi
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"

# The public validator builds both harnesses and checks every paired arm, without a corpus.
validate-bench-release-0534-apis:
    just bench-release-0534-apis 12 10 validate

# Owner direction, 20 December 2026 (docs/journal/decisions.md; registration
# docs/journal/2026-12-20-release-0534-apis-registration.md): beside the §3.5 preflight, which
# times only the streaming reader, a paired i9 comparison of the 0.5.34 candidate (7adb4a0d)
# against v0.5.33 on each public decode API separately: decode_parallel (mibz2-whole), the
# in-memory reader read and lent (mibz2-inmem, mibz2-inmem-lent), the streaming reader read and
# lent (mibz2, mibz2-mem-lent), and end-to-end file-to-file decodes through each
# (mibz2-file, mibz2-file-inmem, mibz2-file-whole). Wikidata x1 and x4 with text, records,
# random, pattern, onebyte and runs; unrestricted (every online CPU) at 10 threads; every arm
# paired round by round with the same arm of a v0.5.33 build. Both builds use this commit's
# examples/ab.rs, so only the library differs; the base copy has its one call of
# parallel::with_general_from (0.5.34 API, reached only by the general-dispatch research arms,
# none of them run here) replaced by an error, and the diff is kept in the bundle. Judged by
# bench/release_apis.py (the §3.5 rule per API; Wikidata x4 judged as primary).
bench-release-0534-apis ROUNDS="12" THREADS="10" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b
    BASE=3271d52f660922c0d5d08856b407fa67e069f665
    BASE_TAG=v0.5.33
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    W=$PWD/target/release-0534-apis
    mkdir -p "$W"
    # the candidate: PIN's library, built in its own worktree under this commit's harness (so
    # nothing on master after the pin, a test fix included, reaches what is measured)
    CW=$W/cand
    AB=$CW/target/release/examples/ab
    B=$W/base
    arms="mibz2-whole mibz2-inmem mibz2-inmem-lent mibz2 mibz2-mem-lent mibz2-file mibz2-file-inmem mibz2-file-whole"
    git cat-file -e "$BASE^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$BASE"
    # the base build: v0.5.33's library under this commit's harness
    base_build() {
      if [ -d "$B" ] && [ ! -e "$B/.git" ]; then rm -rf "$B"; fi
      if [ -d "$B" ]; then
        [ "$(git -C "$B" rev-parse HEAD)" = "$BASE" ] || { echo "bench-release-0534-apis: $B is not at $BASE"; return 1; }
      else
        git worktree add -q --detach "$B" "$BASE"
      fi
      git -C "$B" checkout -q "$BASE" -- examples/ab.rs
      git -C "$B" diff --quiet "$BASE" -- src Cargo.toml Cargo.lock \
        || { echo "bench-release-0534-apis: the base worktree's library differs from $BASE"; return 1; }
      cp examples/ab.rs "$B/examples/ab.rs"
      python3 - "$B/examples/ab.rs" <<'PY'
    import sys
    from pathlib import Path
    p = Path(sys.argv[1])
    s = p.read_text()
    old = "            mibz2::parallel::with_general_from(from, || decode_routed(arm, threads, path, h, last))\n"
    if s.count(old) != 1:
        sys.exit("bench-release-0534-apis: the harness's with_general_from call is not where expected")
    p.write_text(s.replace(old, '            { let _ = from; Err("ab: this release has no parallel::with_general_from".to_string()) }\n'))
    PY
      (cd "$B" && cargo build -q --locked --release --example ab)
    }
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      if [ -d "$CW" ] && [ ! -e "$CW/.git" ]; then rm -rf "$CW"; fi
      if [ -d "$CW" ]; then
        [ "$(git -C "$CW" rev-parse HEAD)" = "$PIN" ] || { echo "bench-release-0534-apis: $CW is not at $PIN"; return 1; }
      else
        git worktree add -q --detach "$CW" "$PIN"
      fi
      git -C "$CW" checkout -q "$PIN" -- examples/ab.rs
      git -C "$CW" diff --quiet "$PIN" -- src Cargo.toml Cargo.lock \
        || { echo "bench-release-0534-apis: the candidate worktree's library differs from $PIN"; return 1; }
      cp examples/ab.rs "$CW/examples/ab.rs"
      (cd "$CW" && cargo build -q --locked --release --example ab)
    }
    all_arms() {
      local a out=""
      for a in $arms; do out="$out,$a,$a@$B/target/release/examples/ab"; done
      echo "${out#,}"
    }
    if [ "$dry" = validate ]; then
      cand_build
      base_build
      "$AB" validate --arms "$(all_arms)"
      exit 0
    fi
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-release-0534-apis (docs/journal/2026-12-20-release-0534-apis-registration.md): ${PIN:0:8} against $BASE_TAG (${BASE:0:8}) at $(git rev-parse HEAD), every public decode API paired, unrestricted at {{THREADS}} threads, {{ROUNDS}} rounds"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-release-0534-apis: the checkout has local changes"; exit 1; }
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q --no-tags origin $PIN
    git fetch -q origin "+refs/tags/$BASE_TAG:refs/tags/$BASE_TAG"
    [ "$(git rev-parse --verify "$BASE_TAG^{commit}")" = "$BASE" ] \
      || { echo "bench-release-0534-apis: $BASE_TAG is not $BASE"; exit 1; }
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-release-0534-apis: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "candidate src, Cargo.toml and Cargo.lock: $PIN's (worktree $CW)" | tee "$O/pin.txt"
    base_build
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$CW/examples/ab.rs" > "$O/cand-harness.diff" || true
    diff <(git show HEAD:examples/ab.rs) "$B/examples/ab.rs" > "$O/base-harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" "$B/target/release/examples/ab" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    C=$W/corpora-${O##*/}
    mkdir "$C"
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2"
    cat "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" > "$C/wikidata-x4.bz2"
    "$AB" gen "$C" 16 >/dev/null
    files=("$C/wikidata.bz2" "$C/wikidata-x4.bz2")
    for g in text records random pattern onebyte runs; do files+=("$C/$g.bz2"); done
    sha256sum "${files[@]}" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    "$AB" validate --arms "$(all_arms)" | tail -1 | tee "$O/plan.txt"
    # unrestricted, as a user's process runs: every online CPU, nothing held (the x4 release
    # recipe's placement), the settle from bench/settle_policy.json's unpinned family
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads "{{THREADS}}")
    if [ "${#settle[@]}" -gt 0 ] && [ "$(python3 bench/settle_policy.py settle-free --driver "$AB" --family unpinned --threads "{{THREADS}}")" = yes ]; then
      placement=(--unpinned --sysfs-state "${settle[@]}")
    elif [ "${#settle[@]}" -gt 0 ]; then
      placement=(--unpinned --prespin-ms 100 --sysfs-state "${settle[@]}")
    else
      placement=(--settle 2 --unpinned --prespin-ms 100 --sysfs-state)
    fi
    python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads "{{THREADS}}"
    [ -z "$dry" ] || { echo "bench-release-0534-apis: DRY RUN: no timing kept; not evidence" | tee "$O/DRY-RUN.txt"; bash bench/bundle.sh "$O"; exit 0; }
    "$AB" run "$O/runs.jsonl" --arms "$(all_arms)" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      "${placement[@]}" "${files[@]}"
    date -u +%FT%TZ > "$O/timed.txt"
    "$AB" summary "$O/runs.jsonl" --ref mibz2 > "$O/summary.txt" || true
    python3 bench/release_apis.py judge "$O/runs.jsonl" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      --json "$O/verdict.json" | tee "$O/verdict.txt" \
      || echo "bench-release-0534-apis: not a pass (verdict.txt says which API and why); the bundle is kept"
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"

# The public validator exercises the complete default grid without opening a corpus.
validate-bench-recalibrate-0535:
    just bench-recalibrate-0535 4 12 12 5 validate

# Pre-release §5c worker-count recalibration for 0.5.35 (the S* worker-kernel composition as the
# default path, #3858: retained ranks, AVX2 bm8 narrow elimination, settle-v6, AVX2 magic scan, on
# worker-kernel-stack; decode_parallel through retained ranks), decoder pin this checkout's own HEAD
# (the release branch head the queue row pins; docs/journal/2026-12-21-recalibration-0535-registration.md):
# 0.5.34's design unchanged, pinned (4, 6, 8, 10) and unpinned (4, 6, 8, 10, 12, 16, 20) against the
# shipped trims (including journal §76's unpinned 8/32 from 10 threads); every settle from
# bench/settle_policy.json, by family.
bench-recalibrate-0535 COPIES="4" ROUNDS="12" ROUNDS_P8="12" REPS="5" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=$(git rev-parse HEAD)
    W=$PWD/target/recalibrate-0535
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    # The decoder is PIN's, built in its own worktree under this commit's harness and arm
    # tests (examples/ab.rs, tests/recalibrate_arms.rs), so nothing on master after the pin, a
    # test fix included, reaches what is measured. PIN's tree-entry digest is recorded in pin.txt.
    SW=$W/cand
    AB=$SW/target/release/examples/ab
    inputs=(src Cargo.toml Cargo.lock .github/ci_scope.py)
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      mkdir -p "$W"
      if [ -d "$SW" ] && [ ! -e "$SW/.git" ]; then rm -rf "$SW"; fi
      if [ -d "$SW" ]; then
        # a worktree left by an earlier run at another pin is scratch: move it to this pin
        # (the inputs check below still refuses anything that differs from PIN)
        [ "$(git -C "$SW" rev-parse HEAD)" = "$PIN" ] || git -C "$SW" checkout -q -f --detach "$PIN"
      else
        git worktree add -q --detach "$SW" "$PIN"
      fi
      git -C "$SW" checkout -q "$PIN" -- examples/ab.rs tests/recalibrate_arms.rs
      git -C "$SW" diff --quiet "$PIN" -- "${inputs[@]}" \
        || { echo "bench-recalibrate-0535: the candidate worktree's inputs differ from $PIN"; return 1; }
      cp examples/ab.rs "$SW/examples/ab.rs"
      cp tests/recalibrate_arms.rs "$SW/tests/recalibrate_arms.rs"
      (cd "$SW" && cargo build -q --locked --release --example ab)
    }
    arms="mibz2-occ-2-8 mibz2-occ-3-12 mibz2-occ-4-16 mibz2-occ-5-20 mibz2-occ-6-24 mibz2-occ-7-28 mibz2-occ-8-32 mibz2-occ-9-27 mibz2-occ-9-36 mibz2-occ-10-40 mibz2-occ-10-48 mibz2-occ-10-64 mibz2-inmem mibz2-mem mibz2-occ-10-80 mibz2-oce-2-8 mibz2-oce-3-12 mibz2-oce-4-16 mibz2-oce-5-20 mibz2-oce-6-24"
    dram_specs=("u:10:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40" \
                  "u:20:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-10-40,mibz2-occ-10-80" \
                  "u:6:mibz2-occ-6-24:mibz2-oce-6-24" \
                  "p:4:mibz2-occ-3-12:mibz2-oce-3-12")
    # pinned, one CPU a core: one `ab run` a count, its own arms alone (the shipped trim first);
    # the spinner held on a free core where there is one (4, 6 and 8 threads); at 10, with no
    # spinner; each settle from bench/settle_policy.json's pinned family
    hold=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { hold=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    # Pass "validate" for the same grid with no child, corpus or row file.
    grid() {
      local t spec r
      # the settle before each run, from bench/settle_policy.json (its pinned and unpinned
      # families; nothing for a driver without the windowed gate, which keeps ab's 2 s)
      local -a pset uset
      mapfile -t pset < <(python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads 4,6,8,10)
      mapfile -t uset < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20)
      for spec in "10:mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "8:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-occ-7-28,mibz2-occ-8-32" \
                  "6:mibz2-occ-5-20,mibz2-occ-4-16,mibz2-occ-6-24,mibz2-oce-6-24" \
                  "4:mibz2-occ-3-12,mibz2-occ-2-8,mibz2-occ-4-16,mibz2-oce-3-12"; do
        t=${spec%%:*}; r={{ROUNDS}}; [ "$t" = 8 ] && r={{ROUNDS_P8}}
        echo "pinned at $t threads, $r rounds, settle ${pset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/pinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds "$r" \
          "${pset[@]}" --spread "${hold[@]}" "${files[@]}" || return
      done
      # unpinned, every online CPU, no spinner; the unpinned family's settle at EVERY count so slow
      # clock mode (b) hysteresis is excluded (RELEASING.md §5.4). Shipped unpinned trim from
      # 10 threads is lazy 8/32 (UNPINNED_FROM_TEN = 8, journal §76), listed first.
      for spec in "10:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "12:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-48,mibz2-occ-9-27" \
                  "16:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-64,mibz2-occ-9-27" \
                  "20:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-80,mibz2-occ-9-27" \
                  "8:mibz2-occ-8-32,mibz2-occ-7-28" \
                  "6:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-oce-6-24" \
                  "4:mibz2-occ-4-16,mibz2-occ-3-12,mibz2-oce-4-16"; do
        t=${spec%%:*}
        echo "unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/unpinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
      # the guarded architecture choice (RELEASING §5c.2): the public in-memory reader's pool dispatch
      # from ten threads unpinned (#3317, now BzReader::parallel_in_memory), the shipped dispatch
      # (mibz2-inmem) against its forced stream path over the same bytes (mibz2-mem)
      for t in 10 12 16 20; do
        echo "dispatch, unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: mibz2-inmem,mibz2-mem"
        "$AB" "$@" run "$O/dispatch.jsonl" --arms mibz2-inmem,mibz2-mem --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
    }
    validate_plan() {
      local spec place t ref cands
      grid validate || return
      "$AB" validate --arms "${arms// /,}" || return
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        "$AB" validate --arms "$ref,$cands" || return
      done
    }
    if [ "$dry" = validate ]; then
      cand_build
      O=$W/validation
      files=("$W/wikidata-x{{COPIES}}.bz2" "$O/text.bz2" "$O/random.bz2")
      validate_plan
      exit 0
    fi
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-recalibrate-0535 (docs/journal/2026-12-21-recalibration-0535-registration.md): 0.5.35 §5c worker-count recalibration on ${PIN:0:8}'s decoder at $(git rev-parse HEAD), pinned at 4, 6, 8 and 10 threads and unpinned at 4, 6, 8, 10, 12, 16 and 20, the shipped trim against its neighbours, the untrimmed plan and the other kernel, on {{COPIES}} copies of the Wikidata sample, text and random, {{ROUNDS}} paired rounds ({{ROUNDS_P8}} pinned at 8), each settle from bench/settle_policy.json; then the memory controller, {{REPS}} reps"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-recalibrate-0535: the checkout has local changes"; exit 1; }
    [ -z "$dry" ] || echo "bench-recalibrate-0535: DRY RUN: the untimed preflight; no timing kept; not evidence" | tee "$O/DRY-RUN.txt"
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin master 2>/dev/null || true
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-recalibrate-0535: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "src, Cargo.toml, Cargo.lock and .github/ci_scope.py: $PIN's (worktree $SW)" | tee "$O/pin.txt"
    echo "input digest: $(git ls-tree "$PIN" -- src Cargo.toml Cargo.lock .github/ci_scope.py | sha256sum | cut -d' ' -f1)" | tee -a "$O/pin.txt"
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$SW/examples/ab.rs" > "$O/harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    # the guards, generated afresh for this run (text comes from the pinned tag's source tree)
    G=$W/gen-${O##*/}
    mkdir "$G"
    "$AB" gen "$G" 16 >/dev/null
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    files=("$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2")
    validate_plan | tee "$O/plan.txt"
    if [ -n "$dry" ]; then
      for f in "${files[@]}"; do
        for arm in $arms; do
          printf '%s %s ' "$(basename "$f")" "$arm"
          AB_SHA256=1 "$AB" child "$arm" 4 "$f" | tail -1 | python3 -c 'import json,sys
    r = json.load(sys.stdin)
    if r.get("err") or not r["out"] or not r["sha256"]:
        sys.exit(f"failed child: {r}")
    print(r["out"], r["sha256"])'
        done
      done | tee "$O/untimed-check.txt"
      python3 - "$O/untimed-check.txt" $arms <<'PY' | tee -a "$O/untimed-check.txt"
    import sys
    outs = {}
    for line in open(sys.argv[1]):
        corpus, arm, size, digest = line.split()
        seen = outs.setdefault(corpus, {})
        if arm in seen:
            raise SystemExit(f"duplicate row: {corpus} {arm}")
        seen[arm] = (size, digest)
    for corpus, rows in outs.items():
        if set(rows) != set(sys.argv[2:]) or len(set(rows.values())) != 1:
            raise SystemExit(f"missing or unequal outputs: {corpus} {rows}")
    if len(outs) != 3:
        raise SystemExit(f"missing corpus: {list(outs)}")
    print("every arm's output the same on every corpus")
    PY
      python3 bench/test_two_arm.py | tail -1 | tee "$O/scorer-checks.txt"
      (cd "$SW" && cargo test -q --release --test recalibrate_arms) 2>&1 | tail -3 | tee "$O/arm-checks.txt"
      date -u +%FT%TZ > "$O/finished.txt"
      bash bench/bundle.sh "$O"
      exit 0
    fi
    { python3 bench/settle_policy.py describe --driver "$AB" --family pinned --threads 4,6,8,10; python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20; } | tee "$O/settle.txt"
    grid
    date -u +%FT%TZ > "$O/timed.txt"
    # each placement one Holm family at α 0.025: pinned, 14 cells
    python3 bench/two_arm.py "$O/pinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,8,6,4 \
      --hold-max-threads "$hold_max" --rounds-at 8={{ROUNDS_P8}} \
      --ref-at mibz2-occ-7-28=10 --ref-at mibz2-occ-6-24=8 --ref-at mibz2-occ-5-20=6 --ref-at mibz2-occ-3-12=4 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10,6 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,8 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=8 \
      --cand mibz2-occ-4-16 --judge-at mibz2-occ-4-16=6,4 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-2-8 --judge-at mibz2-occ-2-8=4 \
      --cand mibz2-oce-3-12 --judge-at mibz2-oce-3-12=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/pinned-verdict.txt" \
      || echo "bench-recalibrate-0535: the pinned family is VOID (pinned-verdict.txt says why); the bundle is kept"
    # unpinned, 25 cells against shipped lazy 8/32 at 8, 10, 12, 16 and 20 threads
    python3 bench/two_arm.py "$O/unpinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,12,16,20,8,6,4 \
      --hold-max-threads 0 --unpinned \
      --ref-at mibz2-occ-8-32=8,10,12,16,20 --ref-at mibz2-occ-6-24=6 --ref-at mibz2-occ-4-16=4 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8,10,12,16,20 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10,12,16,20 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10,12,16,20 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10,12,16,20 \
      --cand mibz2-occ-10-48 --judge-at mibz2-occ-10-48=12 \
      --cand mibz2-occ-10-64 --judge-at mibz2-occ-10-64=16 \
      --cand mibz2-occ-10-80 --judge-at mibz2-occ-10-80=20 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=6 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-3-12 --judge-at mibz2-occ-3-12=4 \
      --cand mibz2-oce-4-16 --judge-at mibz2-oce-4-16=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-10-48/mibz2-occ-10-40 --pair mibz2-occ-10-64/mibz2-occ-10-40 \
      --pair mibz2-occ-10-80/mibz2-occ-10-40 --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/unpinned-verdict.txt" \
      || echo "bench-recalibrate-0535: the unpinned family is VOID (unpinned-verdict.txt says why); the bundle is kept"
    # the dispatch, one Holm family at α 0.025: 4 cells, shipped dispatch against the forced stream path
    python3 bench/two_arm.py "$O/dispatch.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem --judge-at mibz2-mem=10,12,16,20 \
      | tee "$O/dispatch-verdict.txt" \
      || echo "bench-recalibrate-0535: the dispatch family is VOID (dispatch-verdict.txt says why); the bundle is kept"
    # DRAM diagnostic (decides nothing): system-wide IMC when perf_event_paranoid <= 0
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ]; then
      perf --version | tee "$O/perf_version.txt"
      : > "$O/dram.txt"
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        IFS=, read -ra cs <<< "$cands"
        un=(); [ "$place" = u ] && un=(--unpinned)
        f="$O/dram-$place$t.jsonl"
        if python3 bench/counters.py run --ab "$AB" --arm "$ref" $(printf -- '--arm %s ' "${cs[@]}") --events imc \
            "${un[@]}" --threads "$t" --reps {{REPS}} --file "$W/wikidata-x{{COPIES}}.bz2" --out "$f"; then
          for c in "${cs[@]}"; do
            echo "== $([ "$place" = u ] && echo unpinned || echo pinned) at $t threads: $c against $ref" | tee -a "$O/dram.txt"
            python3 bench/counters.py report "$f" --ref "$ref" --cand "$c" --events imc \
              --threads "$t" --reps {{REPS}} | tee -a "$O/dram.txt" \
              || echo "bench-recalibrate-0535: the DRAM diagnostic for $c at $t is VOID (dram.txt says why); the verdicts stand" | tee -a "$O/dram.txt"
          done
        else
          echo "bench-recalibrate-0535: the DRAM diagnostic at $place$t failed to count; the verdicts stand" | tee -a "$O/dram.txt"
        fi
      done
    else
      echo "bench-recalibrate-0535: the DRAM diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 0); the verdicts stand" | tee "$O/dram.txt"
    fi
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"


# The public validator exercises the complete default grid without opening a corpus.
validate-bench-recalibrate-0535-retuned:
    just bench-recalibrate-0535-retuned 4 12 12 5 validate

# Pre-release §5c worker-count recalibration for 0.5.35 on the retuned candidate (#3873: lazy 6/24 at
# exactly 10 unpinned threads, adopted by bench-recalibrate-0535 at 7dd82f53), decoder pin this
# checkout's own HEAD (docs/journal/2026-12-22-recalibration-0535-retuned-registration.md):
# bench-recalibrate-0535's design with one change, the shipped trim as the reference: unpinned at
# 10 threads the reference is lazy 6/24 and lazy 8/32 a candidate (12 to 20 keep 8/32).
bench-recalibrate-0535-retuned COPIES="4" ROUNDS="12" ROUNDS_P8="12" REPS="5" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=$(git rev-parse HEAD)
    W=$PWD/target/recalibrate-0535-retuned
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    # The decoder is PIN's, built in its own worktree under this commit's harness and arm
    # tests (examples/ab.rs, tests/recalibrate_arms.rs), so nothing on master after the pin, a
    # test fix included, reaches what is measured. PIN's tree-entry digest is recorded in pin.txt.
    SW=$W/cand
    AB=$SW/target/release/examples/ab
    inputs=(src Cargo.toml Cargo.lock .github/ci_scope.py)
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      mkdir -p "$W"
      if [ -d "$SW" ] && [ ! -e "$SW/.git" ]; then rm -rf "$SW"; fi
      if [ -d "$SW" ]; then
        # a worktree left by an earlier run at another pin is scratch: move it to this pin
        # (the inputs check below still refuses anything that differs from PIN)
        [ "$(git -C "$SW" rev-parse HEAD)" = "$PIN" ] || git -C "$SW" checkout -q -f --detach "$PIN"
      else
        git worktree add -q --detach "$SW" "$PIN"
      fi
      git -C "$SW" checkout -q "$PIN" -- examples/ab.rs tests/recalibrate_arms.rs
      git -C "$SW" diff --quiet "$PIN" -- "${inputs[@]}" \
        || { echo "bench-recalibrate-0535-retuned: the candidate worktree's inputs differ from $PIN"; return 1; }
      cp examples/ab.rs "$SW/examples/ab.rs"
      cp tests/recalibrate_arms.rs "$SW/tests/recalibrate_arms.rs"
      (cd "$SW" && cargo build -q --locked --release --example ab)
    }
    arms="mibz2-occ-2-8 mibz2-occ-3-12 mibz2-occ-4-16 mibz2-occ-5-20 mibz2-occ-6-24 mibz2-occ-7-28 mibz2-occ-8-32 mibz2-occ-9-27 mibz2-occ-9-36 mibz2-occ-10-40 mibz2-occ-10-48 mibz2-occ-10-64 mibz2-inmem mibz2-mem mibz2-occ-10-80 mibz2-oce-2-8 mibz2-oce-3-12 mibz2-oce-4-16 mibz2-oce-5-20 mibz2-oce-6-24"
    dram_specs=("u:10:mibz2-occ-6-24:mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36" \
                  "u:20:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-10-40,mibz2-occ-10-80" \
                  "u:6:mibz2-occ-6-24:mibz2-oce-6-24" \
                  "p:4:mibz2-occ-3-12:mibz2-oce-3-12")
    # pinned, one CPU a core: one `ab run` a count, its own arms alone (the shipped trim first);
    # the spinner held on a free core where there is one (4, 6 and 8 threads); at 10, with no
    # spinner; each settle from bench/settle_policy.json's pinned family
    hold=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { hold=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    # Pass "validate" for the same grid with no child, corpus or row file.
    grid() {
      local t spec r
      # the settle before each run, from bench/settle_policy.json (its pinned and unpinned
      # families; nothing for a driver without the windowed gate, which keeps ab's 2 s)
      local -a pset uset
      mapfile -t pset < <(python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads 4,6,8,10)
      mapfile -t uset < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20)
      for spec in "10:mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "8:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-occ-7-28,mibz2-occ-8-32" \
                  "6:mibz2-occ-5-20,mibz2-occ-4-16,mibz2-occ-6-24,mibz2-oce-6-24" \
                  "4:mibz2-occ-3-12,mibz2-occ-2-8,mibz2-occ-4-16,mibz2-oce-3-12"; do
        t=${spec%%:*}; r={{ROUNDS}}; [ "$t" = 8 ] && r={{ROUNDS_P8}}
        echo "pinned at $t threads, $r rounds, settle ${pset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/pinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds "$r" \
          "${pset[@]}" --spread "${hold[@]}" "${files[@]}" || return
      done
      # unpinned, every online CPU, no spinner; the unpinned family's settle at EVERY count so slow
      # clock mode (b) hysteresis is excluded (RELEASING.md §5.4). Shipped unpinned trim from
      # 10 threads is lazy 8/32 (UNPINNED_FROM_TEN = 8, journal §76), listed first.
      for spec in "10:mibz2-occ-6-24,mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "12:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-48,mibz2-occ-9-27" \
                  "16:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-64,mibz2-occ-9-27" \
                  "20:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-80,mibz2-occ-9-27" \
                  "8:mibz2-occ-8-32,mibz2-occ-7-28" \
                  "6:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-oce-6-24" \
                  "4:mibz2-occ-4-16,mibz2-occ-3-12,mibz2-oce-4-16"; do
        t=${spec%%:*}
        echo "unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/unpinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
      # the guarded architecture choice (RELEASING §5c.2): the public in-memory reader's pool dispatch
      # from ten threads unpinned (#3317, now BzReader::parallel_in_memory), the shipped dispatch
      # (mibz2-inmem) against its forced stream path over the same bytes (mibz2-mem)
      for t in 10 12 16 20; do
        echo "dispatch, unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: mibz2-inmem,mibz2-mem"
        "$AB" "$@" run "$O/dispatch.jsonl" --arms mibz2-inmem,mibz2-mem --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
    }
    validate_plan() {
      local spec place t ref cands
      grid validate || return
      "$AB" validate --arms "${arms// /,}" || return
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        "$AB" validate --arms "$ref,$cands" || return
      done
    }
    if [ "$dry" = validate ]; then
      cand_build
      O=$W/validation
      files=("$W/wikidata-x{{COPIES}}.bz2" "$O/text.bz2" "$O/random.bz2")
      validate_plan
      exit 0
    fi
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-recalibrate-0535-retuned (docs/journal/2026-12-22-recalibration-0535-retuned-registration.md): 0.5.35 §5c worker-count recalibration on ${PIN:0:8}'s decoder at $(git rev-parse HEAD), pinned at 4, 6, 8 and 10 threads and unpinned at 4, 6, 8, 10, 12, 16 and 20, the shipped trim against its neighbours, the untrimmed plan and the other kernel, on {{COPIES}} copies of the Wikidata sample, text and random, {{ROUNDS}} paired rounds ({{ROUNDS_P8}} pinned at 8), each settle from bench/settle_policy.json; then the memory controller, {{REPS}} reps"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-recalibrate-0535-retuned: the checkout has local changes"; exit 1; }
    [ -z "$dry" ] || echo "bench-recalibrate-0535-retuned: DRY RUN: the untimed preflight; no timing kept; not evidence" | tee "$O/DRY-RUN.txt"
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin master 2>/dev/null || true
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-recalibrate-0535-retuned: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "src, Cargo.toml, Cargo.lock and .github/ci_scope.py: $PIN's (worktree $SW)" | tee "$O/pin.txt"
    echo "input digest: $(git ls-tree "$PIN" -- src Cargo.toml Cargo.lock .github/ci_scope.py | sha256sum | cut -d' ' -f1)" | tee -a "$O/pin.txt"
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$SW/examples/ab.rs" > "$O/harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    # the guards, generated afresh for this run (text comes from the pinned tag's source tree)
    G=$W/gen-${O##*/}
    mkdir "$G"
    "$AB" gen "$G" 16 >/dev/null
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    files=("$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2")
    validate_plan | tee "$O/plan.txt"
    if [ -n "$dry" ]; then
      for f in "${files[@]}"; do
        for arm in $arms; do
          printf '%s %s ' "$(basename "$f")" "$arm"
          AB_SHA256=1 "$AB" child "$arm" 4 "$f" | tail -1 | python3 -c 'import json,sys
    r = json.load(sys.stdin)
    if r.get("err") or not r["out"] or not r["sha256"]:
        sys.exit(f"failed child: {r}")
    print(r["out"], r["sha256"])'
        done
      done | tee "$O/untimed-check.txt"
      python3 - "$O/untimed-check.txt" $arms <<'PY' | tee -a "$O/untimed-check.txt"
    import sys
    outs = {}
    for line in open(sys.argv[1]):
        corpus, arm, size, digest = line.split()
        seen = outs.setdefault(corpus, {})
        if arm in seen:
            raise SystemExit(f"duplicate row: {corpus} {arm}")
        seen[arm] = (size, digest)
    for corpus, rows in outs.items():
        if set(rows) != set(sys.argv[2:]) or len(set(rows.values())) != 1:
            raise SystemExit(f"missing or unequal outputs: {corpus} {rows}")
    if len(outs) != 3:
        raise SystemExit(f"missing corpus: {list(outs)}")
    print("every arm's output the same on every corpus")
    PY
      python3 bench/test_two_arm.py | tail -1 | tee "$O/scorer-checks.txt"
      (cd "$SW" && cargo test -q --release --test recalibrate_arms) 2>&1 | tail -3 | tee "$O/arm-checks.txt"
      date -u +%FT%TZ > "$O/finished.txt"
      bash bench/bundle.sh "$O"
      exit 0
    fi
    { python3 bench/settle_policy.py describe --driver "$AB" --family pinned --threads 4,6,8,10; python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20; } | tee "$O/settle.txt"
    grid
    date -u +%FT%TZ > "$O/timed.txt"
    # each placement one Holm family at α 0.025: pinned, 14 cells
    python3 bench/two_arm.py "$O/pinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,8,6,4 \
      --hold-max-threads "$hold_max" --rounds-at 8={{ROUNDS_P8}} \
      --ref-at mibz2-occ-7-28=10 --ref-at mibz2-occ-6-24=8 --ref-at mibz2-occ-5-20=6 --ref-at mibz2-occ-3-12=4 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10,6 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,8 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=8 \
      --cand mibz2-occ-4-16 --judge-at mibz2-occ-4-16=6,4 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-2-8 --judge-at mibz2-occ-2-8=4 \
      --cand mibz2-oce-3-12 --judge-at mibz2-oce-3-12=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/pinned-verdict.txt" \
      || echo "bench-recalibrate-0535-retuned: the pinned family is VOID (pinned-verdict.txt says why); the bundle is kept"
    # unpinned, 25 cells against shipped lazy 6/24 at 10 and lazy 8/32 at 8, 12, 16 and 20 threads
    python3 bench/two_arm.py "$O/unpinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,12,16,20,8,6,4 \
      --hold-max-threads 0 --unpinned \
      --ref-at mibz2-occ-8-32=8,12,16,20 --ref-at mibz2-occ-6-24=6,10 --ref-at mibz2-occ-4-16=4 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8,10,12,16,20 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10,12,16,20 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10,12,16,20 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10,12,16,20 \
      --cand mibz2-occ-10-48 --judge-at mibz2-occ-10-48=12 \
      --cand mibz2-occ-10-64 --judge-at mibz2-occ-10-64=16 \
      --cand mibz2-occ-10-80 --judge-at mibz2-occ-10-80=20 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=6 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-3-12 --judge-at mibz2-occ-3-12=4 \
      --cand mibz2-oce-4-16 --judge-at mibz2-oce-4-16=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-10-48/mibz2-occ-10-40 --pair mibz2-occ-10-64/mibz2-occ-10-40 \
      --pair mibz2-occ-10-80/mibz2-occ-10-40 --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/unpinned-verdict.txt" \
      || echo "bench-recalibrate-0535-retuned: the unpinned family is VOID (unpinned-verdict.txt says why); the bundle is kept"
    # the dispatch, one Holm family at α 0.025: 4 cells, shipped dispatch against the forced stream path
    python3 bench/two_arm.py "$O/dispatch.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem --judge-at mibz2-mem=10,12,16,20 \
      | tee "$O/dispatch-verdict.txt" \
      || echo "bench-recalibrate-0535-retuned: the dispatch family is VOID (dispatch-verdict.txt says why); the bundle is kept"
    # DRAM diagnostic (decides nothing): system-wide IMC when perf_event_paranoid <= 0
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ]; then
      perf --version | tee "$O/perf_version.txt"
      : > "$O/dram.txt"
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        IFS=, read -ra cs <<< "$cands"
        un=(); [ "$place" = u ] && un=(--unpinned)
        f="$O/dram-$place$t.jsonl"
        if python3 bench/counters.py run --ab "$AB" --arm "$ref" $(printf -- '--arm %s ' "${cs[@]}") --events imc \
            "${un[@]}" --threads "$t" --reps {{REPS}} --file "$W/wikidata-x{{COPIES}}.bz2" --out "$f"; then
          for c in "${cs[@]}"; do
            echo "== $([ "$place" = u ] && echo unpinned || echo pinned) at $t threads: $c against $ref" | tee -a "$O/dram.txt"
            python3 bench/counters.py report "$f" --ref "$ref" --cand "$c" --events imc \
              --threads "$t" --reps {{REPS}} | tee -a "$O/dram.txt" \
              || echo "bench-recalibrate-0535-retuned: the DRAM diagnostic for $c at $t is VOID (dram.txt says why); the verdicts stand" | tee -a "$O/dram.txt"
          done
        else
          echo "bench-recalibrate-0535-retuned: the DRAM diagnostic at $place$t failed to count; the verdicts stand" | tee -a "$O/dram.txt"
        fi
      done
    else
      echo "bench-recalibrate-0535-retuned: the DRAM diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 0); the verdicts stand" | tee "$O/dram.txt"
    fi
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"


# The public validator exercises the complete default grid without opening a corpus.
validate-bench-recalibrate-0537-retuned:
    just bench-recalibrate-0537-retuned 4 12 12 5 validate

# Pre-release §5c worker-count recalibration for 0.5.37 on the retuned candidate (lazy 7/28 at
# exactly 12 unpinned threads, adopted by bench-recalibrate-0535-retuned at fbc95900), decoder pin this
# checkout's own HEAD (docs/journal/2026-12-25-recalibration-0537-retuned-registration.md):
# bench-recalibrate-0535-retuned's design with one change, the shipped trim as the reference: unpinned
# at 12 threads the reference is lazy 7/28 and lazy 8/32 a candidate (8, 16 and 20 keep 8/32).
bench-recalibrate-0537-retuned COPIES="4" ROUNDS="12" ROUNDS_P8="12" REPS="5" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=$(git rev-parse HEAD)
    W=$PWD/target/recalibrate-0537-retuned
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    # The decoder is PIN's, built in its own worktree under this commit's harness and arm
    # tests (examples/ab.rs, tests/recalibrate_arms.rs), so nothing on master after the pin, a
    # test fix included, reaches what is measured. PIN's tree-entry digest is recorded in pin.txt.
    SW=$W/cand
    AB=$SW/target/release/examples/ab
    inputs=(src Cargo.toml Cargo.lock .github/ci_scope.py)
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      mkdir -p "$W"
      if [ -d "$SW" ] && [ ! -e "$SW/.git" ]; then rm -rf "$SW"; fi
      if [ -d "$SW" ]; then
        # a worktree left by an earlier run at another pin is scratch: move it to this pin
        # (the inputs check below still refuses anything that differs from PIN)
        [ "$(git -C "$SW" rev-parse HEAD)" = "$PIN" ] || git -C "$SW" checkout -q -f --detach "$PIN"
      else
        git worktree add -q --detach "$SW" "$PIN"
      fi
      git -C "$SW" checkout -q "$PIN" -- examples/ab.rs tests/recalibrate_arms.rs
      git -C "$SW" diff --quiet "$PIN" -- "${inputs[@]}" \
        || { echo "bench-recalibrate-0537-retuned: the candidate worktree's inputs differ from $PIN"; return 1; }
      cp examples/ab.rs "$SW/examples/ab.rs"
      cp tests/recalibrate_arms.rs "$SW/tests/recalibrate_arms.rs"
      (cd "$SW" && cargo build -q --locked --release --example ab)
    }
    arms="mibz2-occ-2-8 mibz2-occ-3-12 mibz2-occ-4-16 mibz2-occ-5-20 mibz2-occ-6-24 mibz2-occ-7-28 mibz2-occ-8-32 mibz2-occ-9-27 mibz2-occ-9-36 mibz2-occ-10-40 mibz2-occ-10-48 mibz2-occ-10-64 mibz2-inmem mibz2-mem mibz2-occ-10-80 mibz2-oce-2-8 mibz2-oce-3-12 mibz2-oce-4-16 mibz2-oce-5-20 mibz2-oce-6-24"
    dram_specs=("u:10:mibz2-occ-6-24:mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36" \
                  "u:20:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-10-40,mibz2-occ-10-80" \
                  "u:6:mibz2-occ-6-24:mibz2-oce-6-24" \
                  "p:4:mibz2-occ-3-12:mibz2-oce-3-12")
    # pinned, one CPU a core: one `ab run` a count, its own arms alone (the shipped trim first);
    # the spinner held on a free core where there is one (4, 6 and 8 threads); at 10, with no
    # spinner; each settle from bench/settle_policy.json's pinned family
    hold=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { hold=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    # Pass "validate" for the same grid with no child, corpus or row file.
    grid() {
      local t spec r
      # the settle before each run, from bench/settle_policy.json (its pinned and unpinned
      # families; nothing for a driver without the windowed gate, which keeps ab's 2 s)
      local -a pset uset
      mapfile -t pset < <(python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads 4,6,8,10)
      mapfile -t uset < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20)
      for spec in "10:mibz2-occ-7-28,mibz2-occ-6-24,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "8:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-occ-7-28,mibz2-occ-8-32" \
                  "6:mibz2-occ-5-20,mibz2-occ-4-16,mibz2-occ-6-24,mibz2-oce-6-24" \
                  "4:mibz2-occ-3-12,mibz2-occ-2-8,mibz2-occ-4-16,mibz2-oce-3-12"; do
        t=${spec%%:*}; r={{ROUNDS}}; [ "$t" = 8 ] && r={{ROUNDS_P8}}
        echo "pinned at $t threads, $r rounds, settle ${pset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/pinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds "$r" \
          "${pset[@]}" --spread "${hold[@]}" "${files[@]}" || return
      done
      # unpinned, every online CPU, no spinner; the unpinned family's settle at EVERY count so slow
      # clock mode (b) hysteresis is excluded (RELEASING.md §5.4). Shipped unpinned trim from
      # 10 threads is lazy 6/24 at 10, 7/28 at 12 and 8/32 at 16 and 20, listed first.
      for spec in "10:mibz2-occ-6-24,mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "12:mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-48,mibz2-occ-9-27" \
                  "16:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-64,mibz2-occ-9-27" \
                  "20:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-80,mibz2-occ-9-27" \
                  "8:mibz2-occ-8-32,mibz2-occ-7-28" \
                  "6:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-oce-6-24" \
                  "4:mibz2-occ-4-16,mibz2-occ-3-12,mibz2-oce-4-16"; do
        t=${spec%%:*}
        echo "unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/unpinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
      # the guarded architecture choice (RELEASING §5c.2): the public in-memory reader's pool dispatch
      # from ten threads unpinned (#3317, now BzReader::parallel_in_memory), the shipped dispatch
      # (mibz2-inmem) against its forced stream path over the same bytes (mibz2-mem)
      for t in 10 12 16 20; do
        echo "dispatch, unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: mibz2-inmem,mibz2-mem"
        "$AB" "$@" run "$O/dispatch.jsonl" --arms mibz2-inmem,mibz2-mem --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
    }
    validate_plan() {
      local spec place t ref cands
      grid validate || return
      "$AB" validate --arms "${arms// /,}" || return
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        "$AB" validate --arms "$ref,$cands" || return
      done
    }
    if [ "$dry" = validate ]; then
      cand_build
      O=$W/validation
      files=("$W/wikidata-x{{COPIES}}.bz2" "$O/text.bz2" "$O/random.bz2")
      validate_plan
      exit 0
    fi
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-recalibrate-0537-retuned (docs/journal/2026-12-25-recalibration-0537-retuned-registration.md): 0.5.37 §5c worker-count recalibration on ${PIN:0:8}'s decoder at $(git rev-parse HEAD), pinned at 4, 6, 8 and 10 threads and unpinned at 4, 6, 8, 10, 12, 16 and 20, the shipped trim against its neighbours, the untrimmed plan and the other kernel, on {{COPIES}} copies of the Wikidata sample, text and random, {{ROUNDS}} paired rounds ({{ROUNDS_P8}} pinned at 8), each settle from bench/settle_policy.json; then the memory controller, {{REPS}} reps"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-recalibrate-0537-retuned: the checkout has local changes"; exit 1; }
    [ -z "$dry" ] || echo "bench-recalibrate-0537-retuned: DRY RUN: the untimed preflight; no timing kept; not evidence" | tee "$O/DRY-RUN.txt"
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin master 2>/dev/null || true
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-recalibrate-0537-retuned: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "src, Cargo.toml, Cargo.lock and .github/ci_scope.py: $PIN's (worktree $SW)" | tee "$O/pin.txt"
    echo "input digest: $(git ls-tree "$PIN" -- src Cargo.toml Cargo.lock .github/ci_scope.py | sha256sum | cut -d' ' -f1)" | tee -a "$O/pin.txt"
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$SW/examples/ab.rs" > "$O/harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    # the guards, generated afresh for this run (text comes from the pinned tag's source tree)
    G=$W/gen-${O##*/}
    mkdir "$G"
    "$AB" gen "$G" 16 >/dev/null
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    files=("$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2")
    validate_plan | tee "$O/plan.txt"
    if [ -n "$dry" ]; then
      for f in "${files[@]}"; do
        for arm in $arms; do
          printf '%s %s ' "$(basename "$f")" "$arm"
          AB_SHA256=1 "$AB" child "$arm" 4 "$f" | tail -1 | python3 -c 'import json,sys
    r = json.load(sys.stdin)
    if r.get("err") or not r["out"] or not r["sha256"]:
        sys.exit(f"failed child: {r}")
    print(r["out"], r["sha256"])'
        done
      done | tee "$O/untimed-check.txt"
      python3 - "$O/untimed-check.txt" $arms <<'PY' | tee -a "$O/untimed-check.txt"
    import sys
    outs = {}
    for line in open(sys.argv[1]):
        corpus, arm, size, digest = line.split()
        seen = outs.setdefault(corpus, {})
        if arm in seen:
            raise SystemExit(f"duplicate row: {corpus} {arm}")
        seen[arm] = (size, digest)
    for corpus, rows in outs.items():
        if set(rows) != set(sys.argv[2:]) or len(set(rows.values())) != 1:
            raise SystemExit(f"missing or unequal outputs: {corpus} {rows}")
    if len(outs) != 3:
        raise SystemExit(f"missing corpus: {list(outs)}")
    print("every arm's output the same on every corpus")
    PY
      python3 bench/test_two_arm.py | tail -1 | tee "$O/scorer-checks.txt"
      (cd "$SW" && cargo test -q --release --test recalibrate_arms) 2>&1 | tail -3 | tee "$O/arm-checks.txt"
      date -u +%FT%TZ > "$O/finished.txt"
      bash bench/bundle.sh "$O"
      exit 0
    fi
    { python3 bench/settle_policy.py describe --driver "$AB" --family pinned --threads 4,6,8,10; python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20; } | tee "$O/settle.txt"
    grid
    date -u +%FT%TZ > "$O/timed.txt"
    # each placement one Holm family at α 0.025: pinned, 14 cells
    python3 bench/two_arm.py "$O/pinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,8,6,4 \
      --hold-max-threads "$hold_max" --rounds-at 8={{ROUNDS_P8}} \
      --ref-at mibz2-occ-7-28=10 --ref-at mibz2-occ-6-24=8 --ref-at mibz2-occ-5-20=6 --ref-at mibz2-occ-3-12=4 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=10,6 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,8 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=8 \
      --cand mibz2-occ-4-16 --judge-at mibz2-occ-4-16=6,4 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-2-8 --judge-at mibz2-occ-2-8=4 \
      --cand mibz2-oce-3-12 --judge-at mibz2-oce-3-12=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/pinned-verdict.txt" \
      || echo "bench-recalibrate-0537-retuned: the pinned family is VOID (pinned-verdict.txt says why); the bundle is kept"
    # unpinned, 25 cells against shipped lazy 6/24 at 10, lazy 7/28 at 12 and lazy 8/32 at 8, 16 and 20 threads
    python3 bench/two_arm.py "$O/unpinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,12,16,20,8,6,4 \
      --hold-max-threads 0 --unpinned \
      --ref-at mibz2-occ-8-32=8,16,20 --ref-at mibz2-occ-7-28=12 --ref-at mibz2-occ-6-24=6,10 --ref-at mibz2-occ-4-16=4 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8,10,16,20 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,12 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10,12,16,20 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10,12,16,20 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10,12,16,20 \
      --cand mibz2-occ-10-48 --judge-at mibz2-occ-10-48=12 \
      --cand mibz2-occ-10-64 --judge-at mibz2-occ-10-64=16 \
      --cand mibz2-occ-10-80 --judge-at mibz2-occ-10-80=20 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=6 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-3-12 --judge-at mibz2-occ-3-12=4 \
      --cand mibz2-oce-4-16 --judge-at mibz2-oce-4-16=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-10-48/mibz2-occ-10-40 --pair mibz2-occ-10-64/mibz2-occ-10-40 \
      --pair mibz2-occ-10-80/mibz2-occ-10-40 --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/unpinned-verdict.txt" \
      || echo "bench-recalibrate-0537-retuned: the unpinned family is VOID (unpinned-verdict.txt says why); the bundle is kept"
    # the dispatch, one Holm family at α 0.025: 4 cells, shipped dispatch against the forced stream path
    python3 bench/two_arm.py "$O/dispatch.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem --judge-at mibz2-mem=10,12,16,20 \
      | tee "$O/dispatch-verdict.txt" \
      || echo "bench-recalibrate-0537-retuned: the dispatch family is VOID (dispatch-verdict.txt says why); the bundle is kept"
    # DRAM diagnostic (decides nothing): system-wide IMC when perf_event_paranoid <= 0
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ]; then
      perf --version | tee "$O/perf_version.txt"
      : > "$O/dram.txt"
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        IFS=, read -ra cs <<< "$cands"
        un=(); [ "$place" = u ] && un=(--unpinned)
        f="$O/dram-$place$t.jsonl"
        if python3 bench/counters.py run --ab "$AB" --arm "$ref" $(printf -- '--arm %s ' "${cs[@]}") --events imc \
            "${un[@]}" --threads "$t" --reps {{REPS}} --file "$W/wikidata-x{{COPIES}}.bz2" --out "$f"; then
          for c in "${cs[@]}"; do
            echo "== $([ "$place" = u ] && echo unpinned || echo pinned) at $t threads: $c against $ref" | tee -a "$O/dram.txt"
            python3 bench/counters.py report "$f" --ref "$ref" --cand "$c" --events imc \
              --threads "$t" --reps {{REPS}} | tee -a "$O/dram.txt" \
              || echo "bench-recalibrate-0537-retuned: the DRAM diagnostic for $c at $t is VOID (dram.txt says why); the verdicts stand" | tee -a "$O/dram.txt"
          done
        else
          echo "bench-recalibrate-0537-retuned: the DRAM diagnostic at $place$t failed to count; the verdicts stand" | tee -a "$O/dram.txt"
        fi
      done
    else
      echo "bench-recalibrate-0537-retuned: the DRAM diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 0); the verdicts stand" | tee "$O/dram.txt"
    fi
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"


# The public validator exercises the complete default grid without opening a corpus.
validate-bench-recalibrate-0537-r3:
    just bench-recalibrate-0537-r3 4 12 12 5 validate

# Pre-release §5c worker-count recalibration for 0.5.37 on the second retuned candidate (lazy 6/24 at
# 10 threads pinned one a core, adopted by bench-recalibrate-0537-retuned at 6ea9d4e0), decoder pin this
# checkout's own HEAD (docs/journal/2026-12-25-recalibration-0537-r3-registration.md):
# bench-recalibrate-0537-retuned's design with one change, the shipped trim as the reference: pinned
# at 10 threads the reference is lazy 6/24 and lazy 7/28 a candidate.
bench-recalibrate-0537-r3 COPIES="4" ROUNDS="12" ROUNDS_P8="12" REPS="5" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=$(git rev-parse HEAD)
    W=$PWD/target/recalibrate-0537-r3
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    # The decoder is PIN's, built in its own worktree under this commit's harness and arm
    # tests (examples/ab.rs, tests/recalibrate_arms.rs), so nothing on master after the pin, a
    # test fix included, reaches what is measured. PIN's tree-entry digest is recorded in pin.txt.
    SW=$W/cand
    AB=$SW/target/release/examples/ab
    inputs=(src Cargo.toml Cargo.lock .github/ci_scope.py)
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      mkdir -p "$W"
      if [ -d "$SW" ] && [ ! -e "$SW/.git" ]; then rm -rf "$SW"; fi
      if [ -d "$SW" ]; then
        # a worktree left by an earlier run at another pin is scratch: move it to this pin
        # (the inputs check below still refuses anything that differs from PIN)
        [ "$(git -C "$SW" rev-parse HEAD)" = "$PIN" ] || git -C "$SW" checkout -q -f --detach "$PIN"
      else
        git worktree add -q --detach "$SW" "$PIN"
      fi
      git -C "$SW" checkout -q "$PIN" -- examples/ab.rs tests/recalibrate_arms.rs
      git -C "$SW" diff --quiet "$PIN" -- "${inputs[@]}" \
        || { echo "bench-recalibrate-0537-r3: the candidate worktree's inputs differ from $PIN"; return 1; }
      cp examples/ab.rs "$SW/examples/ab.rs"
      cp tests/recalibrate_arms.rs "$SW/tests/recalibrate_arms.rs"
      (cd "$SW" && cargo build -q --locked --release --example ab)
    }
    arms="mibz2-occ-2-8 mibz2-occ-3-12 mibz2-occ-4-16 mibz2-occ-5-20 mibz2-occ-6-24 mibz2-occ-7-28 mibz2-occ-8-32 mibz2-occ-9-27 mibz2-occ-9-36 mibz2-occ-10-40 mibz2-occ-10-48 mibz2-occ-10-64 mibz2-inmem mibz2-mem mibz2-occ-10-80 mibz2-oce-2-8 mibz2-oce-3-12 mibz2-oce-4-16 mibz2-oce-5-20 mibz2-oce-6-24"
    dram_specs=("u:10:mibz2-occ-6-24:mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36" \
                  "u:20:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-10-40,mibz2-occ-10-80" \
                  "u:6:mibz2-occ-6-24:mibz2-oce-6-24" \
                  "p:4:mibz2-occ-3-12:mibz2-oce-3-12")
    # pinned, one CPU a core: one `ab run` a count, its own arms alone (the shipped trim first);
    # the spinner held on a free core where there is one (4, 6 and 8 threads); at 10, with no
    # spinner; each settle from bench/settle_policy.json's pinned family
    hold=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { hold=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    # Pass "validate" for the same grid with no child, corpus or row file.
    grid() {
      local t spec r
      # the settle before each run, from bench/settle_policy.json (its pinned and unpinned
      # families; nothing for a driver without the windowed gate, which keeps ab's 2 s)
      local -a pset uset
      mapfile -t pset < <(python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads 4,6,8,10)
      mapfile -t uset < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20)
      for spec in "10:mibz2-occ-6-24,mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "8:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-occ-7-28,mibz2-occ-8-32" \
                  "6:mibz2-occ-5-20,mibz2-occ-4-16,mibz2-occ-6-24,mibz2-oce-6-24" \
                  "4:mibz2-occ-3-12,mibz2-occ-2-8,mibz2-occ-4-16,mibz2-oce-3-12"; do
        t=${spec%%:*}; r={{ROUNDS}}; [ "$t" = 8 ] && r={{ROUNDS_P8}}
        echo "pinned at $t threads, $r rounds, settle ${pset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/pinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds "$r" \
          "${pset[@]}" --spread "${hold[@]}" "${files[@]}" || return
      done
      # unpinned, every online CPU, no spinner; the unpinned family's settle at EVERY count so slow
      # clock mode (b) hysteresis is excluded (RELEASING.md §5.4). Shipped unpinned trim from
      # 10 threads is lazy 6/24 at 10, 7/28 at 12 and 8/32 at 16 and 20, listed first.
      for spec in "10:mibz2-occ-6-24,mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "12:mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-48,mibz2-occ-9-27" \
                  "16:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-64,mibz2-occ-9-27" \
                  "20:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-80,mibz2-occ-9-27" \
                  "8:mibz2-occ-8-32,mibz2-occ-7-28" \
                  "6:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-oce-6-24" \
                  "4:mibz2-occ-4-16,mibz2-occ-3-12,mibz2-oce-4-16"; do
        t=${spec%%:*}
        echo "unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/unpinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
      # the guarded architecture choice (RELEASING §5c.2): the public in-memory reader's pool dispatch
      # from ten threads unpinned (#3317, now BzReader::parallel_in_memory), the shipped dispatch
      # (mibz2-inmem) against its forced stream path over the same bytes (mibz2-mem)
      for t in 10 12 16 20; do
        echo "dispatch, unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: mibz2-inmem,mibz2-mem"
        "$AB" "$@" run "$O/dispatch.jsonl" --arms mibz2-inmem,mibz2-mem --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
    }
    validate_plan() {
      local spec place t ref cands
      grid validate || return
      "$AB" validate --arms "${arms// /,}" || return
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        "$AB" validate --arms "$ref,$cands" || return
      done
    }
    if [ "$dry" = validate ]; then
      cand_build
      O=$W/validation
      files=("$W/wikidata-x{{COPIES}}.bz2" "$O/text.bz2" "$O/random.bz2")
      validate_plan
      exit 0
    fi
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-recalibrate-0537-r3 (docs/journal/2026-12-25-recalibration-0537-r3-registration.md): 0.5.37 §5c worker-count recalibration on ${PIN:0:8}'s decoder at $(git rev-parse HEAD), pinned at 4, 6, 8 and 10 threads and unpinned at 4, 6, 8, 10, 12, 16 and 20, the shipped trim against its neighbours, the untrimmed plan and the other kernel, on {{COPIES}} copies of the Wikidata sample, text and random, {{ROUNDS}} paired rounds ({{ROUNDS_P8}} pinned at 8), each settle from bench/settle_policy.json; then the memory controller, {{REPS}} reps"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-recalibrate-0537-r3: the checkout has local changes"; exit 1; }
    [ -z "$dry" ] || echo "bench-recalibrate-0537-r3: DRY RUN: the untimed preflight; no timing kept; not evidence" | tee "$O/DRY-RUN.txt"
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin master 2>/dev/null || true
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-recalibrate-0537-r3: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "src, Cargo.toml, Cargo.lock and .github/ci_scope.py: $PIN's (worktree $SW)" | tee "$O/pin.txt"
    echo "input digest: $(git ls-tree "$PIN" -- src Cargo.toml Cargo.lock .github/ci_scope.py | sha256sum | cut -d' ' -f1)" | tee -a "$O/pin.txt"
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$SW/examples/ab.rs" > "$O/harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    # the guards, generated afresh for this run (text comes from the pinned tag's source tree)
    G=$W/gen-${O##*/}
    mkdir "$G"
    # The three inputs of this recipe's runs at 24c75b11 and 1167b7d6. `ab gen` takes this checkout's
    # tree for the text, and only warns, where git cannot read the pinned commit (v0.5.22's), so
    # the bytes are checked before anything is timed. The missing commit is fetched into a scratch
    # repository that `gen` reads beside this one, whose own history and shallow list stay as they are.
    TEXT_PIN=88178376434fea67bcdb08db1eecc4f73f2ed1f6
    inputs_match() {
      sha256sum -c --quiet - <<SUMS
    0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e  $W/wikidata-x{{COPIES}}.bz2
    2329ab0e69c0b109a26afcbe9ed59b227ceb1a8eeadf9e7a2b44571f21f5ee01  $G/text.bz2
    f24831b171e595ef5e93d9f3f56fd267ec3122cfa482f55cf6c73547c0af20e1  $G/random.bz2
    SUMS
    }
    "$AB" gen "$G" 16 >/dev/null
    if ! inputs_match; then
      echo "bench-recalibrate-0537-r3: fetching the pinned text commit $TEXT_PIN and generating again"
      T=$W/text-pin.git
      [ -d "$T" ] || git init -q --bare "$T"
      git -C "$T" fetch -q --depth=1 --no-tags "$(git remote get-url origin)" "$TEXT_PIN"
      GIT_ALTERNATE_OBJECT_DIRECTORIES="$T/objects" "$AB" gen "$G" 16 >/dev/null
      inputs_match || { echo "bench-recalibrate-0537-r3: an input is not the registered bytes; nothing was timed"; exit 1; }
    fi
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    files=("$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2")
    validate_plan | tee "$O/plan.txt"
    if [ -n "$dry" ]; then
      for f in "${files[@]}"; do
        for arm in $arms; do
          printf '%s %s ' "$(basename "$f")" "$arm"
          AB_SHA256=1 "$AB" child "$arm" 4 "$f" | tail -1 | python3 -c 'import json,sys
    r = json.load(sys.stdin)
    if r.get("err") or not r["out"] or not r["sha256"]:
        sys.exit(f"failed child: {r}")
    print(r["out"], r["sha256"])'
        done
      done | tee "$O/untimed-check.txt"
      python3 - "$O/untimed-check.txt" $arms <<'PY' | tee -a "$O/untimed-check.txt"
    import sys
    outs = {}
    for line in open(sys.argv[1]):
        corpus, arm, size, digest = line.split()
        seen = outs.setdefault(corpus, {})
        if arm in seen:
            raise SystemExit(f"duplicate row: {corpus} {arm}")
        seen[arm] = (size, digest)
    for corpus, rows in outs.items():
        if set(rows) != set(sys.argv[2:]) or len(set(rows.values())) != 1:
            raise SystemExit(f"missing or unequal outputs: {corpus} {rows}")
    if len(outs) != 3:
        raise SystemExit(f"missing corpus: {list(outs)}")
    print("every arm's output the same on every corpus")
    PY
      python3 bench/test_two_arm.py | tail -1 | tee "$O/scorer-checks.txt"
      (cd "$SW" && cargo test -q --release --test recalibrate_arms) 2>&1 | tail -3 | tee "$O/arm-checks.txt"
      date -u +%FT%TZ > "$O/finished.txt"
      bash bench/bundle.sh "$O"
      exit 0
    fi
    { python3 bench/settle_policy.py describe --driver "$AB" --family pinned --threads 4,6,8,10; python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20; } | tee "$O/settle.txt"
    grid
    date -u +%FT%TZ > "$O/timed.txt"
    # each placement one Holm family at α 0.025: pinned, 14 cells
    python3 bench/two_arm.py "$O/pinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,8,6,4 \
      --hold-max-threads "$hold_max" --rounds-at 8={{ROUNDS_P8}} \
      --ref-at mibz2-occ-6-24=8,10 --ref-at mibz2-occ-5-20=6 --ref-at mibz2-occ-3-12=4 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=6 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,8 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=10,8 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=8 \
      --cand mibz2-occ-4-16 --judge-at mibz2-occ-4-16=6,4 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-2-8 --judge-at mibz2-occ-2-8=4 \
      --cand mibz2-oce-3-12 --judge-at mibz2-oce-3-12=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/pinned-verdict.txt" \
      || echo "bench-recalibrate-0537-r3: the pinned family is VOID (pinned-verdict.txt says why); the bundle is kept"
    # unpinned, 25 cells against shipped lazy 6/24 at 10, lazy 7/28 at 12 and lazy 8/32 at 8, 16 and 20 threads
    python3 bench/two_arm.py "$O/unpinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,12,16,20,8,6,4 \
      --hold-max-threads 0 --unpinned \
      --ref-at mibz2-occ-8-32=8,16,20 --ref-at mibz2-occ-7-28=12 --ref-at mibz2-occ-6-24=6,10 --ref-at mibz2-occ-4-16=4 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8,10,16,20 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,12 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10,12,16,20 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10,12,16,20 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10,12,16,20 \
      --cand mibz2-occ-10-48 --judge-at mibz2-occ-10-48=12 \
      --cand mibz2-occ-10-64 --judge-at mibz2-occ-10-64=16 \
      --cand mibz2-occ-10-80 --judge-at mibz2-occ-10-80=20 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=6 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-3-12 --judge-at mibz2-occ-3-12=4 \
      --cand mibz2-oce-4-16 --judge-at mibz2-oce-4-16=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-10-48/mibz2-occ-10-40 --pair mibz2-occ-10-64/mibz2-occ-10-40 \
      --pair mibz2-occ-10-80/mibz2-occ-10-40 --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/unpinned-verdict.txt" \
      || echo "bench-recalibrate-0537-r3: the unpinned family is VOID (unpinned-verdict.txt says why); the bundle is kept"
    # the dispatch, one Holm family at α 0.025: 4 cells, shipped dispatch against the forced stream path
    python3 bench/two_arm.py "$O/dispatch.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem --judge-at mibz2-mem=10,12,16,20 \
      | tee "$O/dispatch-verdict.txt" \
      || echo "bench-recalibrate-0537-r3: the dispatch family is VOID (dispatch-verdict.txt says why); the bundle is kept"
    # DRAM diagnostic (decides nothing): system-wide IMC when perf_event_paranoid <= 0
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ]; then
      perf --version | tee "$O/perf_version.txt"
      : > "$O/dram.txt"
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        IFS=, read -ra cs <<< "$cands"
        un=(); [ "$place" = u ] && un=(--unpinned)
        f="$O/dram-$place$t.jsonl"
        if python3 bench/counters.py run --ab "$AB" --arm "$ref" $(printf -- '--arm %s ' "${cs[@]}") --events imc \
            "${un[@]}" --threads "$t" --reps {{REPS}} --file "$W/wikidata-x{{COPIES}}.bz2" --out "$f"; then
          for c in "${cs[@]}"; do
            echo "== $([ "$place" = u ] && echo unpinned || echo pinned) at $t threads: $c against $ref" | tee -a "$O/dram.txt"
            python3 bench/counters.py report "$f" --ref "$ref" --cand "$c" --events imc \
              --threads "$t" --reps {{REPS}} | tee -a "$O/dram.txt" \
              || echo "bench-recalibrate-0537-r3: the DRAM diagnostic for $c at $t is VOID (dram.txt says why); the verdicts stand" | tee -a "$O/dram.txt"
          done
        else
          echo "bench-recalibrate-0537-r3: the DRAM diagnostic at $place$t failed to count; the verdicts stand" | tee -a "$O/dram.txt"
        fi
      done
    else
      echo "bench-recalibrate-0537-r3: the DRAM diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 0); the verdicts stand" | tee "$O/dram.txt"
    fi
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"

# The public validator exercises the complete default grid without opening a corpus.
validate-bench-recalibrate-0543:
    just bench-recalibrate-0543 4 12 12 5 validate

# Pre-release §5c worker-count recalibration for 0.5.43 (the chunk-indexed streaming reader, #4233), decoder pin this
# checkout's own HEAD (docs/journal/2027-01-01-recalibration-0543-registration.md):
# bench-recalibrate-0537-r3's design with the dispatch family's candidate changed and one
# recorded comparison added. From 0.5.43 BzReader::parallel (mibz2-mem) takes the chunk-indexed
# reader, so the forced stream path is mibz2-mem-stream, the stream decoder at its shipped trim
# over the same bytes in memory. mibz2-mem itself, which the in-memory reader now falls back to,
# is timed against the pool too; reader-choice.txt records it and decides nothing in the release.
bench-recalibrate-0543 COPIES="4" ROUNDS="12" ROUNDS_P8="12" REPS="5" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=$(git rev-parse HEAD)
    W=$PWD/target/recalibrate-0543
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    # The decoder is PIN's, built in its own worktree under this commit's harness and arm
    # tests (examples/ab.rs, tests/recalibrate_arms.rs), so nothing on master after the pin, a
    # test fix included, reaches what is measured. PIN's tree-entry digest is recorded in pin.txt.
    SW=$W/cand
    AB=$SW/target/release/examples/ab
    inputs=(src Cargo.toml Cargo.lock .github/ci_scope.py)
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      mkdir -p "$W"
      if [ -d "$SW" ] && [ ! -e "$SW/.git" ]; then rm -rf "$SW"; fi
      if [ -d "$SW" ]; then
        # a worktree left by an earlier run at another pin is scratch: move it to this pin
        # (the inputs check below still refuses anything that differs from PIN)
        [ "$(git -C "$SW" rev-parse HEAD)" = "$PIN" ] || git -C "$SW" checkout -q -f --detach "$PIN"
      else
        git worktree add -q --detach "$SW" "$PIN"
      fi
      git -C "$SW" checkout -q "$PIN" -- examples/ab.rs tests/recalibrate_arms.rs
      git -C "$SW" diff --quiet "$PIN" -- "${inputs[@]}" \
        || { echo "bench-recalibrate-0543: the candidate worktree's inputs differ from $PIN"; return 1; }
      cp examples/ab.rs "$SW/examples/ab.rs"
      cp tests/recalibrate_arms.rs "$SW/tests/recalibrate_arms.rs"
      (cd "$SW" && cargo build -q --locked --release --example ab)
    }
    arms="mibz2-occ-2-8 mibz2-occ-3-12 mibz2-occ-4-16 mibz2-occ-5-20 mibz2-occ-6-24 mibz2-occ-7-28 mibz2-occ-8-32 mibz2-occ-9-27 mibz2-occ-9-36 mibz2-occ-10-40 mibz2-occ-10-48 mibz2-occ-10-64 mibz2-inmem mibz2-mem-stream mibz2-mem mibz2-occ-10-80 mibz2-oce-2-8 mibz2-oce-3-12 mibz2-oce-4-16 mibz2-oce-5-20 mibz2-oce-6-24"
    dram_specs=("u:10:mibz2-occ-6-24:mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36" \
                  "u:20:mibz2-occ-8-32:mibz2-occ-7-28,mibz2-occ-10-40,mibz2-occ-10-80" \
                  "u:6:mibz2-occ-6-24:mibz2-oce-6-24" \
                  "p:4:mibz2-occ-3-12:mibz2-oce-3-12")
    # pinned, one CPU a core: one `ab run` a count, its own arms alone (the shipped trim first);
    # the spinner held on a free core where there is one (4, 6 and 8 threads); at 10, with no
    # spinner; each settle from bench/settle_policy.json's pinned family
    hold=(); hold_cpu=${HOLD_CPU:-auto}; hold_max=0
    [ "$hold_cpu" = off ] || { hold=(--hold-cpu "$hold_cpu" --hold-max-threads 9); hold_max=9; }
    # Pass "validate" for the same grid with no child, corpus or row file.
    grid() {
      local t spec r
      # the settle before each run, from bench/settle_policy.json (its pinned and unpinned
      # families; nothing for a driver without the windowed gate, which keeps ab's 2 s)
      local -a pset uset
      mapfile -t pset < <(python3 bench/settle_policy.py args --driver "$AB" --family pinned --threads 4,6,8,10)
      mapfile -t uset < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20)
      for spec in "10:mibz2-occ-6-24,mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "8:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-occ-7-28,mibz2-occ-8-32" \
                  "6:mibz2-occ-5-20,mibz2-occ-4-16,mibz2-occ-6-24,mibz2-oce-6-24" \
                  "4:mibz2-occ-3-12,mibz2-occ-2-8,mibz2-occ-4-16,mibz2-oce-3-12"; do
        t=${spec%%:*}; r={{ROUNDS}}; [ "$t" = 8 ] && r={{ROUNDS_P8}}
        echo "pinned at $t threads, $r rounds, settle ${pset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/pinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds "$r" \
          "${pset[@]}" --spread "${hold[@]}" "${files[@]}" || return
      done
      # unpinned, every online CPU, no spinner; the unpinned family's settle at EVERY count so slow
      # clock mode (b) hysteresis is excluded (RELEASING.md §5.4). Shipped unpinned trim from
      # 10 threads is lazy 6/24 at 10, 7/28 at 12 and 8/32 at 16 and 20, listed first.
      for spec in "10:mibz2-occ-6-24,mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-9-27" \
                  "12:mibz2-occ-7-28,mibz2-occ-8-32,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-48,mibz2-occ-9-27" \
                  "16:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-64,mibz2-occ-9-27" \
                  "20:mibz2-occ-8-32,mibz2-occ-7-28,mibz2-occ-9-36,mibz2-occ-10-40,mibz2-occ-10-80,mibz2-occ-9-27" \
                  "8:mibz2-occ-8-32,mibz2-occ-7-28" \
                  "6:mibz2-occ-6-24,mibz2-occ-5-20,mibz2-oce-6-24" \
                  "4:mibz2-occ-4-16,mibz2-occ-3-12,mibz2-oce-4-16"; do
        t=${spec%%:*}
        echo "unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: ${spec#*:}"
        "$AB" "$@" run "$O/unpinned.jsonl" --arms "${spec#*:}" --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
      # the guarded architecture choice (RELEASING §5c.2): the public in-memory reader's pool dispatch
      # from ten threads unpinned (#3317, now BzReader::parallel_in_memory), the shipped dispatch
      # (mibz2-inmem) against its forced stream path over the same bytes (mibz2-mem-stream)
      for t in 10 12 16 20; do
        echo "dispatch, unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: mibz2-inmem,mibz2-mem-stream"
        "$AB" "$@" run "$O/dispatch.jsonl" --arms mibz2-inmem,mibz2-mem-stream --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
      # the same pool against what the in-memory reader falls back to from 0.5.43, the
      # chunk-indexed reader (mibz2-mem): recorded for a follow-up, no part of the sweep's verdict
      for t in 10 12 16 20; do
        echo "reader choice, unpinned at $t threads, {{ROUNDS}} rounds, settle ${uset[*]:-ab default}: mibz2-inmem,mibz2-mem"
        "$AB" "$@" run "$O/reader-choice.jsonl" --arms mibz2-inmem,mibz2-mem --threads "$t" --rounds {{ROUNDS}} \
          "${uset[@]}" --unpinned "${files[@]}" || return
      done
    }
    validate_plan() {
      local spec place t ref cands
      grid validate || return
      "$AB" validate --arms "${arms// /,}" || return
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        "$AB" validate --arms "$ref,$cands" || return
      done
    }
    if [ "$dry" = validate ]; then
      cand_build
      O=$W/validation
      files=("$W/wikidata-x{{COPIES}}.bz2" "$O/text.bz2" "$O/random.bz2")
      validate_plan
      exit 0
    fi
    mkdir -p "$W"
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-recalibrate-0543 (docs/journal/2027-01-01-recalibration-0543-registration.md): 0.5.43 §5c worker-count recalibration on ${PIN:0:8}'s decoder at $(git rev-parse HEAD), pinned at 4, 6, 8 and 10 threads and unpinned at 4, 6, 8, 10, 12, 16 and 20, the shipped trim against its neighbours, the untrimmed plan and the other kernel, on {{COPIES}} copies of the Wikidata sample, text and random, {{ROUNDS}} paired rounds ({{ROUNDS_P8}} pinned at 8), each settle from bench/settle_policy.json; then the memory controller, {{REPS}} reps"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-recalibrate-0543: the checkout has local changes"; exit 1; }
    [ -z "$dry" ] || echo "bench-recalibrate-0543: DRY RUN: the untimed preflight; no timing kept; not evidence" | tee "$O/DRY-RUN.txt"
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q origin master 2>/dev/null || true
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-recalibrate-0543: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "src, Cargo.toml, Cargo.lock and .github/ci_scope.py: $PIN's (worktree $SW)" | tee "$O/pin.txt"
    echo "input digest: $(git ls-tree "$PIN" -- src Cargo.toml Cargo.lock .github/ci_scope.py | sha256sum | cut -d' ' -f1)" | tee -a "$O/pin.txt"
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$SW/examples/ab.rs" > "$O/harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$W/wikidata.bz2"
    : > "$W/wikidata-x{{COPIES}}.bz2"
    for i in $(seq {{COPIES}}); do cat "$W/wikidata.bz2" >> "$W/wikidata-x{{COPIES}}.bz2"; done
    # the guards, generated afresh for this run (text comes from the pinned tag's source tree)
    G=$W/gen-${O##*/}
    mkdir "$G"
    # The three inputs of this recipe's runs at 24c75b11 and 1167b7d6. `ab gen` takes this checkout's
    # tree for the text, and only warns, where git cannot read the pinned commit (v0.5.22's), so
    # the bytes are checked before anything is timed. The missing commit is fetched into a scratch
    # repository that `gen` reads beside this one, whose own history and shallow list stay as they are.
    TEXT_PIN=88178376434fea67bcdb08db1eecc4f73f2ed1f6
    inputs_match() {
      sha256sum -c --quiet - <<SUMS
    0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e  $W/wikidata-x{{COPIES}}.bz2
    2329ab0e69c0b109a26afcbe9ed59b227ceb1a8eeadf9e7a2b44571f21f5ee01  $G/text.bz2
    f24831b171e595ef5e93d9f3f56fd267ec3122cfa482f55cf6c73547c0af20e1  $G/random.bz2
    SUMS
    }
    "$AB" gen "$G" 16 >/dev/null
    if ! inputs_match; then
      echo "bench-recalibrate-0543: fetching the pinned text commit $TEXT_PIN and generating again"
      T=$W/text-pin.git
      [ -d "$T" ] || git init -q --bare "$T"
      git -C "$T" fetch -q --depth=1 --no-tags "$(git remote get-url origin)" "$TEXT_PIN"
      GIT_ALTERNATE_OBJECT_DIRECTORIES="$T/objects" "$AB" gen "$G" 16 >/dev/null
      inputs_match || { echo "bench-recalibrate-0543: an input is not the registered bytes; nothing was timed"; exit 1; }
    fi
    sha256sum "$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2" "$W/wikidata.bz2" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    lscpu -e > "$O/lscpu-e.txt" || true
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    cat /sys/devices/system/cpu/online > "$O/cpus-online.txt"
    files=("$W/wikidata-x{{COPIES}}.bz2" "$G/text.bz2" "$G/random.bz2")
    validate_plan | tee "$O/plan.txt"
    if [ -n "$dry" ]; then
      for f in "${files[@]}"; do
        for arm in $arms; do
          printf '%s %s ' "$(basename "$f")" "$arm"
          AB_SHA256=1 "$AB" child "$arm" 4 "$f" | tail -1 | python3 -c 'import json,sys
    r = json.load(sys.stdin)
    if r.get("err") or not r["out"] or not r["sha256"]:
        sys.exit(f"failed child: {r}")
    print(r["out"], r["sha256"])'
        done
      done | tee "$O/untimed-check.txt"
      python3 - "$O/untimed-check.txt" $arms <<'PY' | tee -a "$O/untimed-check.txt"
    import sys
    outs = {}
    for line in open(sys.argv[1]):
        corpus, arm, size, digest = line.split()
        seen = outs.setdefault(corpus, {})
        if arm in seen:
            raise SystemExit(f"duplicate row: {corpus} {arm}")
        seen[arm] = (size, digest)
    for corpus, rows in outs.items():
        if set(rows) != set(sys.argv[2:]) or len(set(rows.values())) != 1:
            raise SystemExit(f"missing or unequal outputs: {corpus} {rows}")
    if len(outs) != 3:
        raise SystemExit(f"missing corpus: {list(outs)}")
    print("every arm's output the same on every corpus")
    PY
      python3 bench/test_two_arm.py | tail -1 | tee "$O/scorer-checks.txt"
      (cd "$SW" && cargo test -q --release --test recalibrate_arms) 2>&1 | tail -3 | tee "$O/arm-checks.txt"
      date -u +%FT%TZ > "$O/finished.txt"
      bash bench/bundle.sh "$O"
      exit 0
    fi
    { python3 bench/settle_policy.py describe --driver "$AB" --family pinned --threads 4,6,8,10; python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads 4,6,8,10,12,16,20; } | tee "$O/settle.txt"
    grid
    date -u +%FT%TZ > "$O/timed.txt"
    # each placement one Holm family at α 0.025: pinned, 14 cells
    python3 bench/two_arm.py "$O/pinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,8,6,4 \
      --hold-max-threads "$hold_max" --rounds-at 8={{ROUNDS_P8}} \
      --ref-at mibz2-occ-6-24=8,10 --ref-at mibz2-occ-5-20=6 --ref-at mibz2-occ-3-12=4 \
      --cand mibz2-occ-6-24 --judge-at mibz2-occ-6-24=6 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,8 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=10,8 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=8 \
      --cand mibz2-occ-4-16 --judge-at mibz2-occ-4-16=6,4 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-2-8 --judge-at mibz2-occ-2-8=4 \
      --cand mibz2-oce-3-12 --judge-at mibz2-oce-3-12=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/pinned-verdict.txt" \
      || echo "bench-recalibrate-0543: the pinned family is VOID (pinned-verdict.txt says why); the bundle is kept"
    # unpinned, 25 cells against shipped lazy 6/24 at 10, lazy 7/28 at 12 and lazy 8/32 at 8, 16 and 20 threads
    python3 bench/two_arm.py "$O/unpinned.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --check-workers --judged 10,12,16,20,8,6,4 \
      --hold-max-threads 0 --unpinned \
      --ref-at mibz2-occ-8-32=8,16,20 --ref-at mibz2-occ-7-28=12 --ref-at mibz2-occ-6-24=6,10 --ref-at mibz2-occ-4-16=4 \
      --cand mibz2-occ-7-28 --judge-at mibz2-occ-7-28=8,10,16,20 \
      --cand mibz2-occ-8-32 --judge-at mibz2-occ-8-32=10,12 \
      --cand mibz2-occ-9-36 --judge-at mibz2-occ-9-36=10,12,16,20 \
      --cand mibz2-occ-9-27 --judge-at mibz2-occ-9-27=10,12,16,20 \
      --cand mibz2-occ-10-40 --judge-at mibz2-occ-10-40=10,12,16,20 \
      --cand mibz2-occ-10-48 --judge-at mibz2-occ-10-48=12 \
      --cand mibz2-occ-10-64 --judge-at mibz2-occ-10-64=16 \
      --cand mibz2-occ-10-80 --judge-at mibz2-occ-10-80=20 \
      --cand mibz2-occ-5-20 --judge-at mibz2-occ-5-20=6 \
      --cand mibz2-oce-6-24 --judge-at mibz2-oce-6-24=6 \
      --cand mibz2-occ-3-12 --judge-at mibz2-occ-3-12=4 \
      --cand mibz2-oce-4-16 --judge-at mibz2-oce-4-16=4 \
      --pair mibz2-occ-9-36/mibz2-occ-8-32 --pair mibz2-occ-10-40/mibz2-occ-9-36 \
      --pair mibz2-occ-10-48/mibz2-occ-10-40 --pair mibz2-occ-10-64/mibz2-occ-10-40 \
      --pair mibz2-occ-10-80/mibz2-occ-10-40 --pair mibz2-occ-9-27/mibz2-occ-9-36 \
      | tee "$O/unpinned-verdict.txt" \
      || echo "bench-recalibrate-0543: the unpinned family is VOID (unpinned-verdict.txt says why); the bundle is kept"
    # the dispatch, one Holm family at α 0.025: 4 cells, shipped dispatch against the forced stream path
    python3 bench/two_arm.py "$O/dispatch.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem-stream --judge-at mibz2-mem-stream=10,12,16,20 \
      | tee "$O/dispatch-verdict.txt" \
      || echo "bench-recalibrate-0543: the dispatch family is VOID (dispatch-verdict.txt says why); the bundle is kept"
    # the pool against the chunk-indexed reader, scored as the dispatch is. Not a *-verdict.txt:
    # bench/release_chain.py stops a release on an adoption in those (the registration says why
    # a win here is a finding and not a stop)
    python3 bench/two_arm.py "$O/reader-choice.jsonl" --main wikidata-x{{COPIES}} --guard text,random --controls "" --rounds {{ROUNDS}} \
      --env "$O/env.json" --cores 10 --cpus 20 --sparse --alpha 0.025 \
      --primary wikidata-x{{COPIES}},text --judged 10,12,16,20 --hold-max-threads 0 --unpinned \
      --ref-at mibz2-inmem=10,12,16,20 \
      --cand mibz2-mem --judge-at mibz2-mem=10,12,16,20 \
      | tee "$O/reader-choice.txt" \
      || echo "bench-recalibrate-0543: the reader choice is VOID (reader-choice.txt says why); the verdicts stand"
    # DRAM diagnostic (decides nothing): system-wide IMC when perf_event_paranoid <= 0
    paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
    echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
    if command -v perf >/dev/null && [ "$paranoid" != unknown ] && [ "$paranoid" -le 0 ]; then
      perf --version | tee "$O/perf_version.txt"
      : > "$O/dram.txt"
      for spec in "${dram_specs[@]}"; do
        IFS=: read -r place t ref cands <<< "$spec"
        IFS=, read -ra cs <<< "$cands"
        un=(); [ "$place" = u ] && un=(--unpinned)
        f="$O/dram-$place$t.jsonl"
        if python3 bench/counters.py run --ab "$AB" --arm "$ref" $(printf -- '--arm %s ' "${cs[@]}") --events imc \
            "${un[@]}" --threads "$t" --reps {{REPS}} --file "$W/wikidata-x{{COPIES}}.bz2" --out "$f"; then
          for c in "${cs[@]}"; do
            echo "== $([ "$place" = u ] && echo unpinned || echo pinned) at $t threads: $c against $ref" | tee -a "$O/dram.txt"
            python3 bench/counters.py report "$f" --ref "$ref" --cand "$c" --events imc \
              --threads "$t" --reps {{REPS}} | tee -a "$O/dram.txt" \
              || echo "bench-recalibrate-0543: the DRAM diagnostic for $c at $t is VOID (dram.txt says why); the verdicts stand" | tee -a "$O/dram.txt"
          done
        else
          echo "bench-recalibrate-0543: the DRAM diagnostic at $place$t failed to count; the verdicts stand" | tee -a "$O/dram.txt"
        fi
      done
    else
      echo "bench-recalibrate-0543: the DRAM diagnostic skipped (no perf, or kernel.perf_event_paranoid $paranoid above 0); the verdicts stand" | tee "$O/dram.txt"
    fi
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"

validate-bench-release-0535-apis:
    just bench-release-0535-apis 12 10 validate

# Owner direction, 21 December 2026 (release-0-5-35, gate (b); registration
# docs/journal/2026-12-21-release-0535-apis-registration.md): 0.5.34's per-API comparison
# repeated for 0.5.35's candidate against v0.5.34. The candidate is this checkout's own HEAD:
# the queue row pins the release branch head once green (which need not be on master), and
# the recipe refuses a checkout whose src, Cargo.toml or Cargo.lock differ from HEAD. Same arms, corpora, placement, rounds and §3.5 rule per API, plus
# --require-gain (owner bar, 21 December 2026): the lent in-memory reader (mibz2-inmem-lent) and
# the streaming reader (mibz2) must each show a Wikidata x4 gain beyond the 95% CI; decode_parallel
# (mibz2-whole, fresh buffers), like every API, must show no Wikidata loss beyond it (§3.5's rule).
bench-release-0535-apis ROUNDS="12" THREADS="10" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=$(git rev-parse HEAD)
    git diff --quiet HEAD -- src Cargo.toml Cargo.lock \
      || { echo "bench-release-0535-apis: the checkout's library differs from its HEAD $PIN"; exit 1; }
    BASE=49ca845b67fec72065650803fb8a789e8b0ddab6
    BASE_TAG=v0.5.34
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    W=$PWD/target/release-0535-apis
    mkdir -p "$W"
    # the candidate: PIN's library, built in its own worktree under this commit's harness (so
    # nothing on master after the pin, a test fix included, reaches what is measured)
    CW=$W/cand
    AB=$CW/target/release/examples/ab
    B=$W/base
    arms="mibz2-whole mibz2-inmem mibz2-inmem-lent mibz2 mibz2-mem-lent mibz2-file mibz2-file-inmem mibz2-file-whole"
    git cat-file -e "$BASE^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$BASE"
    # the base build: v0.5.34's library under this commit's harness (0.5.34 has every API the
    # harness's arms here call, so unlike 0.5.34's recipe the base copy is not patched)
    base_build() {
      if [ -d "$B" ] && [ ! -e "$B/.git" ]; then rm -rf "$B"; fi
      if [ -d "$B" ]; then
        [ "$(git -C "$B" rev-parse HEAD)" = "$BASE" ] || { echo "bench-release-0535-apis: $B is not at $BASE"; return 1; }
      else
        git worktree add -q --detach "$B" "$BASE"
      fi
      git -C "$B" checkout -q "$BASE" -- examples/ab.rs
      git -C "$B" diff --quiet "$BASE" -- src Cargo.toml Cargo.lock \
        || { echo "bench-release-0535-apis: the base worktree's library differs from $BASE"; return 1; }
      cp examples/ab.rs "$B/examples/ab.rs"
      (cd "$B" && cargo build -q --locked --release --example ab)
    }
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      if [ -d "$CW" ] && [ ! -e "$CW/.git" ]; then rm -rf "$CW"; fi
      if [ -d "$CW" ]; then
        [ "$(git -C "$CW" rev-parse HEAD)" = "$PIN" ] || { echo "bench-release-0535-apis: $CW is not at $PIN"; return 1; }
      else
        git worktree add -q --detach "$CW" "$PIN"
      fi
      git -C "$CW" checkout -q "$PIN" -- examples/ab.rs
      git -C "$CW" diff --quiet "$PIN" -- src Cargo.toml Cargo.lock \
        || { echo "bench-release-0535-apis: the candidate worktree's library differs from $PIN"; return 1; }
      cp examples/ab.rs "$CW/examples/ab.rs"
      (cd "$CW" && cargo build -q --locked --release --example ab)
    }
    all_arms() {
      local a out=""
      for a in $arms; do out="$out,$a,$a@$B/target/release/examples/ab"; done
      echo "${out#,}"
    }
    if [ "$dry" = validate ]; then
      cand_build
      base_build
      "$AB" validate --arms "$(all_arms)"
      exit 0
    fi
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-release-0535-apis (docs/journal/2026-12-21-release-0535-apis-registration.md): ${PIN:0:8} against $BASE_TAG (${BASE:0:8}) at $(git rev-parse HEAD), every public decode API paired, unrestricted at {{THREADS}} threads, {{ROUNDS}} rounds"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-release-0535-apis: the checkout has local changes"; exit 1; }
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q --no-tags origin $PIN
    git fetch -q origin "+refs/tags/$BASE_TAG:refs/tags/$BASE_TAG"
    [ "$(git rev-parse --verify "$BASE_TAG^{commit}")" = "$BASE" ] \
      || { echo "bench-release-0535-apis: $BASE_TAG is not $BASE"; exit 1; }
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-release-0535-apis: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "candidate src, Cargo.toml and Cargo.lock: $PIN's (worktree $CW)" | tee "$O/pin.txt"
    base_build
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$CW/examples/ab.rs" > "$O/cand-harness.diff" || true
    diff <(git show HEAD:examples/ab.rs) "$B/examples/ab.rs" > "$O/base-harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" "$B/target/release/examples/ab" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    C=$W/corpora-${O##*/}
    mkdir "$C"
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2"
    cat "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" > "$C/wikidata-x4.bz2"
    "$AB" gen "$C" 16 >/dev/null
    files=("$C/wikidata.bz2" "$C/wikidata-x4.bz2")
    for g in text records random pattern onebyte runs; do files+=("$C/$g.bz2"); done
    sha256sum "${files[@]}" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    "$AB" validate --arms "$(all_arms)" | tail -1 | tee "$O/plan.txt"
    # unrestricted, as a user's process runs: every online CPU, nothing held (the x4 release
    # recipe's placement), the settle from bench/settle_policy.json's unpinned family
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads "{{THREADS}}")
    if [ "${#settle[@]}" -gt 0 ] && [ "$(python3 bench/settle_policy.py settle-free --driver "$AB" --family unpinned --threads "{{THREADS}}")" = yes ]; then
      placement=(--unpinned --sysfs-state "${settle[@]}")
    elif [ "${#settle[@]}" -gt 0 ]; then
      placement=(--unpinned --prespin-ms 100 --sysfs-state "${settle[@]}")
    else
      placement=(--settle 2 --unpinned --prespin-ms 100 --sysfs-state)
    fi
    python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads "{{THREADS}}"
    [ -z "$dry" ] || { echo "bench-release-0535-apis: DRY RUN: no timing kept; not evidence" | tee "$O/DRY-RUN.txt"; bash bench/bundle.sh "$O"; exit 0; }
    "$AB" run "$O/runs.jsonl" --arms "$(all_arms)" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      "${placement[@]}" "${files[@]}"
    date -u +%FT%TZ > "$O/timed.txt"
    "$AB" summary "$O/runs.jsonl" --ref mibz2 > "$O/summary.txt" || true
    python3 bench/release_apis.py judge "$O/runs.jsonl" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      --require-gain mibz2-inmem-lent,mibz2 --json "$O/verdict.json" | tee "$O/verdict.txt" \
      || echo "bench-release-0535-apis: not a pass (verdict.txt says which API and why); the bundle is kept"
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"


validate-bench-release-0535-apis-r2:
    just bench-release-0535-apis-r2 12 10 validate

# Owner decision, 21 December 2026, after bench-release-0535-apis's VALID FAIL (#3866; registration
# docs/journal/2026-12-21-release-0535-apis-r2-registration.md): gate (b) again, on the head that
# keeps S* on the pooled routes and restores decode_parallel's 0.5.34 direct route (Program capture
# with the deferred interval tour; B and M compose with it, R and S do not run there). The same
# per-API comparison against v0.5.34 as bench-release-0535-apis (the candidate is this checkout's
# own HEAD; the recipe refuses a checkout whose src, Cargo.toml or Cargo.lock differ from HEAD),
# with the new bar: --require-gain mibz2-inmem-lent (the lent in-memory reader must show a
# Wikidata x4 gain beyond the 95% CI); decode_parallel and the streaming reader, like every API,
# must show no Wikidata loss beyond it (§3.5's rule).
bench-release-0535-apis-r2 ROUNDS="12" THREADS="10" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=$(git rev-parse HEAD)
    git diff --quiet HEAD -- src Cargo.toml Cargo.lock \
      || { echo "bench-release-0535-apis-r2: the checkout's library differs from its HEAD $PIN"; exit 1; }
    BASE=49ca845b67fec72065650803fb8a789e8b0ddab6
    BASE_TAG=v0.5.34
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    W=$PWD/target/release-0535-apis-r2
    mkdir -p "$W"
    # the candidate: PIN's library, built in its own worktree under this commit's harness (so
    # nothing on master after the pin, a test fix included, reaches what is measured)
    CW=$W/cand
    AB=$CW/target/release/examples/ab
    B=$W/base
    arms="mibz2-whole mibz2-inmem mibz2-inmem-lent mibz2 mibz2-mem-lent mibz2-file mibz2-file-inmem mibz2-file-whole"
    git cat-file -e "$BASE^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$BASE"
    # the base build: v0.5.34's library under this commit's harness (0.5.34 has every API the
    # harness's arms here call, so unlike 0.5.34's recipe the base copy is not patched)
    base_build() {
      if [ -d "$B" ] && [ ! -e "$B/.git" ]; then rm -rf "$B"; fi
      if [ -d "$B" ]; then
        [ "$(git -C "$B" rev-parse HEAD)" = "$BASE" ] || { echo "bench-release-0535-apis-r2: $B is not at $BASE"; return 1; }
      else
        git worktree add -q --detach "$B" "$BASE"
      fi
      git -C "$B" checkout -q "$BASE" -- examples/ab.rs
      git -C "$B" diff --quiet "$BASE" -- src Cargo.toml Cargo.lock \
        || { echo "bench-release-0535-apis-r2: the base worktree's library differs from $BASE"; return 1; }
      cp examples/ab.rs "$B/examples/ab.rs"
      (cd "$B" && cargo build -q --locked --release --example ab)
    }
    cand_build() {
      git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
      if [ -d "$CW" ] && [ ! -e "$CW/.git" ]; then rm -rf "$CW"; fi
      if [ -d "$CW" ]; then
        [ "$(git -C "$CW" rev-parse HEAD)" = "$PIN" ] || { echo "bench-release-0535-apis-r2: $CW is not at $PIN"; return 1; }
      else
        git worktree add -q --detach "$CW" "$PIN"
      fi
      git -C "$CW" checkout -q "$PIN" -- examples/ab.rs
      git -C "$CW" diff --quiet "$PIN" -- src Cargo.toml Cargo.lock \
        || { echo "bench-release-0535-apis-r2: the candidate worktree's library differs from $PIN"; return 1; }
      cp examples/ab.rs "$CW/examples/ab.rs"
      (cd "$CW" && cargo build -q --locked --release --example ab)
    }
    all_arms() {
      local a out=""
      for a in $arms; do out="$out,$a,$a@$B/target/release/examples/ab"; done
      echo "${out#,}"
    }
    if [ "$dry" = validate ]; then
      cand_build
      base_build
      "$AB" validate --arms "$(all_arms)"
      exit 0
    fi
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-release-0535-apis-r2 (docs/journal/2026-12-21-release-0535-apis-r2-registration.md): ${PIN:0:8} against $BASE_TAG (${BASE:0:8}) at $(git rev-parse HEAD), every public decode API paired, unrestricted at {{THREADS}} threads, {{ROUNDS}} rounds"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-release-0535-apis-r2: the checkout has local changes"; exit 1; }
    git cat-file -e $PIN^{commit} 2>/dev/null || git fetch -q --no-tags origin $PIN
    git fetch -q origin "+refs/tags/$BASE_TAG:refs/tags/$BASE_TAG"
    [ "$(git rev-parse --verify "$BASE_TAG^{commit}")" = "$BASE" ] \
      || { echo "bench-release-0535-apis-r2: $BASE_TAG is not $BASE"; exit 1; }
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-release-0535-apis-r2: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows
    cand_build
    echo "candidate src, Cargo.toml and Cargo.lock: $PIN's (worktree $CW)" | tee "$O/pin.txt"
    base_build
    git rev-parse HEAD > "$O/commit.txt"
    diff <(git show "$PIN:examples/ab.rs") "$CW/examples/ab.rs" > "$O/cand-harness.diff" || true
    diff <(git show HEAD:examples/ab.rs) "$B/examples/ab.rs" > "$O/base-harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$AB" "$B/target/release/examples/ab" | tee "$O/binaries.sha256"
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    C=$W/corpora-${O##*/}
    mkdir "$C"
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2"
    cat "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" > "$C/wikidata-x4.bz2"
    "$AB" gen "$C" 16 >/dev/null
    files=("$C/wikidata.bz2" "$C/wikidata-x4.bz2")
    for g in text records random pattern onebyte runs; do files+=("$C/$g.bz2"); done
    sha256sum "${files[@]}" | tee "$O/inputs.sha256"
    "$AB" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    "$AB" validate --arms "$(all_arms)" | tail -1 | tee "$O/plan.txt"
    # unrestricted, as a user's process runs: every online CPU, nothing held (the x4 release
    # recipe's placement), the settle from bench/settle_policy.json's unpinned family
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$AB" --family unpinned --threads "{{THREADS}}")
    if [ "${#settle[@]}" -gt 0 ] && [ "$(python3 bench/settle_policy.py settle-free --driver "$AB" --family unpinned --threads "{{THREADS}}")" = yes ]; then
      placement=(--unpinned --sysfs-state "${settle[@]}")
    elif [ "${#settle[@]}" -gt 0 ]; then
      placement=(--unpinned --prespin-ms 100 --sysfs-state "${settle[@]}")
    else
      placement=(--settle 2 --unpinned --prespin-ms 100 --sysfs-state)
    fi
    python3 bench/settle_policy.py describe --driver "$AB" --family unpinned --threads "{{THREADS}}"
    [ -z "$dry" ] || { echo "bench-release-0535-apis-r2: DRY RUN: no timing kept; not evidence" | tee "$O/DRY-RUN.txt"; bash bench/bundle.sh "$O"; exit 0; }
    "$AB" run "$O/runs.jsonl" --arms "$(all_arms)" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      "${placement[@]}" "${files[@]}"
    date -u +%FT%TZ > "$O/timed.txt"
    "$AB" summary "$O/runs.jsonl" --ref mibz2 > "$O/summary.txt" || true
    python3 bench/release_apis.py judge "$O/runs.jsonl" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      --require-gain mibz2-inmem-lent --json "$O/verdict.json" | tee "$O/verdict.txt" \
      || echo "bench-release-0535-apis-r2: not a pass (verdict.txt says which API and why); the bundle is kept"
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"

# The fresh-buffer transfer test of spell-inline-long (owner direction, 20 December 2026, item 4;
# docs/journal/2026-12-20-spell-long-fresh-registration.md): decode_parallel at 10 threads,
# unrestricted, on Wikidata x4, beside the distinct-block corpus (bench/wikidata-distinct.json)
# and x1; the default build against the same source (7adb4a0d's, the 0.5.34 candidate) built
# with the flag, nothing else different. bench/spell_long_fresh.py judges it.
validate-bench-spell-long-fresh-i9:
    just bench-spell-long-fresh-i9 12 10 validate

bench-spell-long-fresh-i9 ROUNDS="12" THREADS="10" DRY="":
    #!/usr/bin/env bash
    set -euo pipefail
    PIN=7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b
    dry="{{DRY}}"
    export RUSTUP_TOOLCHAIN=1.99.1
    W=$PWD/target/spell-long-fresh
    mkdir -p "$W"
    S=$W/src
    DEF=$W/t-default/release/examples/ab
    LONG=$W/t-long/release/examples/ab
    arms="mibz2-whole,mibz2-whole@$LONG"
    git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$PIN"
    # both builds: PIN's library under this commit's harness, one without and one with the flag
    builds() {
      if [ -d "$S" ] && [ ! -e "$S/.git" ]; then rm -rf "$S"; fi
      if [ -d "$S" ]; then
        [ "$(git -C "$S" rev-parse HEAD)" = "$PIN" ] || { echo "bench-spell-long-fresh-i9: $S is not at $PIN"; return 1; }
      else
        git worktree add -q --detach "$S" "$PIN"
      fi
      git -C "$S" checkout -q "$PIN" -- examples/ab.rs
      git -C "$S" diff --quiet "$PIN" -- src Cargo.toml Cargo.lock \
        || { echo "bench-spell-long-fresh-i9: the worktree's library differs from $PIN"; return 1; }
      cp examples/ab.rs "$S/examples/ab.rs"
      (cd "$S" && cargo build -q --locked --release --target-dir "$W/t-default" --example ab)
      (cd "$S" && cargo build -q --locked --release --target-dir "$W/t-long" --features spell-inline-long --example ab)
    }
    if [ "$dry" = validate ]; then
      builds
      "$DEF" validate --arms "$arms"
      python3 bench/test_spell_long_fresh.py
      exit 0
    fi
    O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
    mkdir "$O"
    exec > >(tee -a "$O/console.log") 2>&1
    echo "bench-spell-long-fresh-i9 (docs/journal/2026-12-20-spell-long-fresh-registration.md): ${PIN:0:8} default against ${PIN:0:8} with spell-inline-long, decode_parallel, unrestricted at {{THREADS}} threads, {{ROUNDS}} rounds, at $(git rev-parse HEAD)"
    date -u +%FT%TZ > "$O/started.txt"
    [ -z "$(git status --porcelain --untracked-files=no)" ] \
      || { echo "bench-spell-long-fresh-i9: the checkout has local changes"; exit 1; }
    rustc -V | grep -q '^rustc 1\.99\.1 ' \
      || { echo "bench-spell-long-fresh-i9: rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"; exit 1; }
    builds
    cargo build -q --locked --release --target-dir "$PWD/target" --example windows --example cut
    git rev-parse HEAD > "$O/commit.txt"
    echo "$PIN" > "$O/pin.txt"
    diff <(git show "$PIN:examples/ab.rs") "$S/examples/ab.rs" > "$O/harness.diff" || true
    { rustc -vV; cargo -vV; } | tee "$O/toolchain.txt"
    sha256sum "$DEF" "$LONG" | tee "$O/binaries.sha256"
    cmp -s "$DEF" "$LONG" && { echo "bench-spell-long-fresh-i9: the two builds are the same binary"; exit 1; }
    # machine-code parity before anything is timed (PERFORMANCE-POLICY §4: a research comparison)
    python3 bench/spell_long_fresh.py machine-code "$DEF" "$LONG" "$O/machine-code" \
      || { echo "bench-spell-long-fresh-i9: machine-code parity not confirmed; nothing timed"; bash bench/bundle.sh "$O"; exit 1; }
    dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
    if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
      git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
        && git archive origin/bench-data "$dir" | tar -x || true
    fi
    python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
    ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
    echo "distinct chunks: $(python3 bench/wikidata_distinct.py fetch bench/wikidata-distinct.json "$ddir")" | tee "$O/distinct-source.txt"
    C=$W/corpora-${O##*/}
    mkdir "$C"
    python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2"
    cat "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" "$C/wikidata.bz2" > "$C/wikidata-x4.bz2"
    python3 bench/wikidata_distinct.py build bench/wikidata-distinct.json "$ddir" "$PWD/target/release/examples/cut" "$C/wikidata-distinct.bz2"
    files=("$C/wikidata-x4.bz2" "$C/wikidata-distinct.bz2" "$C/wikidata.bz2")
    sha256sum "${files[@]}" | tee "$O/inputs.sha256"
    "$DEF" env > "$O/env.json"
    lscpu > "$O/lscpu.txt"
    grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
    "$DEF" validate --arms "$arms" | tail -1 | tee "$O/plan.txt"
    # unrestricted, as a user's process runs (the release recipes' placement and settle)
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$DEF" --family unpinned --threads "{{THREADS}}")
    if [ "${#settle[@]}" -gt 0 ] && [ "$(python3 bench/settle_policy.py settle-free --driver "$DEF" --family unpinned --threads "{{THREADS}}")" = yes ]; then
      placement=(--unpinned --sysfs-state "${settle[@]}")
    elif [ "${#settle[@]}" -gt 0 ]; then
      placement=(--unpinned --prespin-ms 100 --sysfs-state "${settle[@]}")
    else
      placement=(--settle 2 --unpinned --prespin-ms 100 --sysfs-state)
    fi
    python3 bench/settle_policy.py describe --driver "$DEF" --family unpinned --threads "{{THREADS}}"
    [ -z "$dry" ] || { echo "bench-spell-long-fresh-i9: DRY RUN: no timing kept; not evidence" | tee "$O/DRY-RUN.txt"; bash bench/bundle.sh "$O"; exit 0; }
    "$DEF" run "$O/runs.jsonl" --arms "$arms" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      "${placement[@]}" "${files[@]}"
    date -u +%FT%TZ > "$O/timed.txt"
    python3 bench/spell_long_fresh.py judge "$O/runs.jsonl" --threads "{{THREADS}}" --rounds {{ROUNDS}} \
      --json "$O/verdict.json" | tee "$O/verdict.txt" \
      || echo "bench-spell-long-fresh-i9: VOID (verdict.txt says why); the bundle is kept"
    date -u +%FT%TZ > "$O/finished.txt"
    bash bench/bundle.sh "$O"
