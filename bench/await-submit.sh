#!/usr/bin/env bash
# Wait for the coordinator to mark a frozen recipe ready, run it once with `just submit`,
# then suspend the machine.
#
#   just submit-when-ready <recipe> <branch> [--no-suspend] [--hours N] [--args A,B]
#   (or: bash bench/await-submit.sh <recipe> <branch> ...)
# --args A,B passes A and B to the recipe: `just submit <recipe> A B`.
#
# The signal is a tag on origin. The coordinator pushes it only once the recipe is frozen,
# reviewed and green:
#   ready/<recipe>  points at the exact commit to run. The script requires that commit to
#                   be on <branch>, checks it out (detached), then runs
#                   `just submit <recipe>` once. So the branch may move on meanwhile.
#   hold/<recipe>   stop without running anything.
# It polls every 5 minutes, for at most --hours (default 8; 0 looks once and doesn't wait). Whatever the outcome (run passed,
# run failed, hold, timeout or a refusal), it suspends afterwards, unless --no-suspend.
# Nothing is written to the home directory itself. The waiter's state goes where the XDG
# Base Directory spec puts state, under ${XDG_STATE_HOME:-~/.local/state}/<repo>/workstation/,
# where <repo> is the name of the checkout's origin repository:
#   logs/await-submit-<recipe>-<stamp>.log   everything this waiter prints;
#   ran/<recipe>-<sha>                       the once-per-commit markers.
# (Until 15 November 2026 these were ~/await-submit-*.log and ~/.cache/await-submit/; they have
# been moved, and markers in the old place are no longer read.)
# One run at a time on the machine: just before the run, the waiter takes the flock on
# ${XDG_STATE_HOME:-~/.local/state}/workstation/queue.lock (or keeps the one bench/run-queue.sh
# holds and passes down), and refuses if anything else holds it.
#
# Guarantees:
# - a run happens at most once per recipe and commit on this machine: a marker directory
#   under ran/ is made atomically just before the run, so a restarted or second watcher
#   refuses;
# - HOLD is checked once more just before the run;
# - an annotated ready tag is resolved to its commit;
# - a failed check of origin is logged, and retried at the next poll;
# - the exit status is 0 only when the run ran and passed: 1 when it failed, 3 on HOLD,
#   4 on timeout, 5 on a refusal.
# Notices: when a run starts, and when one fails, a LOG is posted on the repository's channel
# (the run's success is posted there by `just submit` with its bundle), so the coordinator sees
# the workstation pick work up without waiting for the bundle. The repository and the channel's
# issue number are the ones bench/workstation-queue.txt declares on its "# repo: owner/name"
# and "# channel: N" lines (the checkout's copy, else origin's default branch's). A notice is
# best effort: one that can't be posted (gh signed out, no network, no channel declared) is
# logged and the run goes on. AWAIT_SUBMIT_NOTICES=0 turns them off.
# Markers: ran/<recipe>-<sha>/started holds the run's start, and ran/<recipe>-<sha>/exit its
# exit status and end once `just submit` returns, so an attempt that never ended (a crash, a
# stall, a lost machine) is distinguishable from a finished one; neither is evidence.
#
# Duration sensing (observational only). A queue entry may declare its upper expected
# duration in an expect=<N><s|m|min|h> column (as `bench-x  bench/x  expect=25m  what...`,
# before or after an args= column; units are required, a malformed value is unknown). While
# the run is going, a small watcher started beside it (holding neither the machine lock nor
# the console pipe) checks the elapsed time; once the run passes WORKSTATION_OVERRUN_FACTOR
# (default 2) times the estimate without ending, it logs a local OVERDUE line and inscribes one
# factual operational incident through the repository's guarded incident record
# (frontier/tools/swarm.py incidents record, read from origin's default branch), named
# deterministically from the repository, recipe, pin, start and threshold, so a retry can
# never mint a second report. It says whether the run had already written its outcome
# (measurements complete, finalisation or publication pending) or not (a suspected stall or a
# slow run). Where that record is unavailable it falls back to a channel LOG and keeps the
# report under state/incidents/. It never kills, restarts, retags, releases or marks anything
# failed, and it exits when the run ends. With no estimate there is no watcher.
# Nothing here names a repository: the file is the same in every repository that uses it.
set -uo pipefail

# Run from a copy, so that checking out another branch can't change this script mid-run.
if [[ "${AWAIT_SUBMIT_COPY:-}" != 1 ]]; then
  tmp=$(mktemp /tmp/await-submit.XXXXXX.sh)
  cp "$0" "$tmp"
  AWAIT_SUBMIT_COPY=1 exec bash "$tmp" "$@"
fi

usage="usage: await-submit.sh <recipe> <branch> [--no-suspend] [--hours N] [--args A,B]"
recipe=${1:?$usage}
branch=${2:?$usage}
shift 2
suspend=1
hours=8
args=()
while (($#)); do
  case $1 in
    --no-suspend) suspend=0 ;;
    --hours) hours=$2; shift ;;
    --args) IFS=, read -r -a args <<<"$2"; shift ;;
    *) echo "unknown option $1"; exit 2 ;;
  esac
  shift
done

# State, per the XDG Base Directory spec (a relative XDG_STATE_HOME is ignored, as it says)
state_home=${XDG_STATE_HOME:-}
[[ $state_home == /* ]] || state_home=$HOME/.local/state
cd "$(git rev-parse --show-toplevel)" || { echo "not in a git checkout"; exit 2; }
name=$(git remote get-url origin 2>/dev/null) || { echo "the checkout has no origin remote"; exit 2; }
name=${name%/}; name=${name%.git}; name=${name##*/}
state=$state_home/$name/workstation
mkdir -p "$state/logs" "$state/ran" || { echo "could not make $state"; exit 2; }
log=$state/logs/await-submit-${recipe}-$(date -u +%Y%m%dT%H%M%SZ).log
exec > >(tee -a "$log") 2>&1
say() { echo "[$(date -u +%H:%M:%S)] $*"; }

# A setting bench/workstation-queue.txt declares on a "# <key>: <value>" line: the checkout's
# copy, else origin's default branch's.
queue_meta() {
  local def
  def=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/master)
  { cat bench/workstation-queue.txt 2>/dev/null; git show "$def:bench/workstation-queue.txt" 2>/dev/null; } \
    | sed -n "s/^#[[:space:]]*$1:[[:space:]]*\([^[:space:]]*\)[[:space:]]*\$/\1/p" | head -1
}
# This recipe's declared upper duration as seconds (an expect= column on its queue line, read
# from origin's default branch first, then the checkout's copy); nothing when unset, and
# "malformed" when it cannot be read as a number with an explicit unit.
queue_expect() {
  local def v
  def=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/master)
  v=$({ git show "$def:bench/workstation-queue.txt" 2>/dev/null; cat bench/workstation-queue.txt 2>/dev/null; } \
    | awk -v r="$recipe" '!/^[[:space:]]*#/ && $1 == r {
        for (k = 3; k <= 5 && k <= NF; k++) if ($k ~ /^expect=/) {print substr($k, 8); exit}
        print ""; exit }')
  [[ -n $v ]] || return 0
  awk -v v="$v" 'BEGIN {
    if (match(v, /^[0-9]+(\.[0-9]+)?/)) { n = substr(v, 1, RLENGTH); u = substr(v, RLENGTH + 1) }
    else { print "malformed"; exit }
    m = (u == "s") ? 1 : (u == "m" || u == "min") ? 60 : (u == "h") ? 3600 : 0
    if (!m || n <= 0) { print "malformed"; exit }
    printf "%d\n", n * m + 0.5 }'
}
# Read now, before the ready commit is checked out (an older commit may not declare them)
repo=${EVIDENCE_REPO:-$(queue_meta repo)}
channel=${EVIDENCE_CHANNEL:-$(queue_meta channel)}
expect_secs=$(queue_expect)

# Post a LOG on the channel (best effort, at most 60 s: a notice never stops or fails the run)
notice() {
  [[ ${AWAIT_SUBMIT_NOTICES:-1} == 1 ]] || return 0
  local gh=${GH:-gh} body url
  if [[ -z $repo || -z $channel ]]; then
    say "notice not posted: bench/workstation-queue.txt declares no '# repo:' or '# channel:'; the run goes on"
    return 0
  fi
  body=$(printf 'FROM: louis via workstation\nTO: coordinator\nRE: %s\nTYPE: LOG\n\n%s\n' \
    "$recipe at ${ready:-?}" "$1")
  if url=$(timeout 60 "$gh" api "repos/$repo/issues/$channel/comments" -f "body=$body" --jq .html_url 2>/dev/null); then
    say "notice posted: $url"
  else
    say "notice not posted (gh failed or timed out); the run goes on"
  fi
  return 0
}

finish() {
  say "outcome: $1"
  if ((suspend)); then
    say "suspending in 30 s (Ctrl-C to cancel)"
    sleep 30
    systemctl suspend || say "systemctl suspend failed"
  fi
  exit "${2:-0}"
}

# Print origin's ready/hold refs, with annotated tags resolved to their commits.
# Fails, and says so, when origin can't be read.
query() {
  local out
  if ! out=$(git ls-remote --tags origin "refs/tags/ready/$recipe" "refs/tags/ready/$recipe^{}" \
               "refs/tags/hold/$recipe" 2>&1); then
    say "could not read origin's tags (retrying at the next poll): $out"
    return 1
  fi
  printf '%s\n' "$out"
}
ready_commit() {  # the peeled commit if the tag is annotated, else the tag's own target
  local peeled plain
  peeled=$(awk -v r="refs/tags/ready/$recipe^{}" '$2==r {print $1}' <<<"$1")
  plain=$(awk -v r="refs/tags/ready/$recipe" '$2==r {print $1}' <<<"$1")
  echo "${peeled:-$plain}"
}

say "waiting for ready/$recipe or hold/$recipe on origin (every 5 min, up to ${hours} h); log $log"

deadline=$(( $(date +%s) + hours * 3600 ))
ready=""
while :; do
  if refs=$(query); then
    if grep -q "refs/tags/hold/$recipe\$" <<<"$refs"; then
      finish "HOLD: the coordinator put the run on hold; nothing was run" 3
    fi
    ready=$(ready_commit "$refs")
  fi
  [[ -n "$ready" ]] && break
  (( $(date +%s) + 300 <= deadline )) || break
  sleep 300
done
[[ -z "$ready" ]] && finish "TIMEOUT: no ready/$recipe after ${hours} h; nothing was run" 4
say "ready/$recipe -> $ready"

if [[ -n "$(git status --porcelain)" ]]; then
  git status --short
  finish "REFUSED: the checkout has uncommitted changes; nothing was run" 5
fi
git fetch origin "$branch" || finish "REFUSED: could not fetch $branch" 5
git merge-base --is-ancestor "$ready" "origin/$branch" 2>/dev/null \
  || finish "REFUSED: the ready commit $ready is not on $branch; nothing was run" 5
git checkout --quiet --detach "$ready" || finish "REFUSED: could not check out $ready" 5
head=$(git rev-parse HEAD)
[[ "$head" == "$ready" ]] || finish "REFUSED: HEAD is $head, not the ready commit $ready; nothing was run" 5

# HOLD once more, just before the run.
if refs=$(query) && grep -q "refs/tags/hold/$recipe\$" <<<"$refs"; then
  finish "HOLD: the coordinator put the run on hold before it started; nothing was run" 3
fi
# One run at a time on the machine: keep the lock a queue runner passed down (flock on the same
# open file succeeds), else take it, held on fd 9 until this waiter exits.
if ! { [[ ${WORKSTATION_LOCK_FD:-} =~ ^[0-9]+$ ]] && flock -n "$WORKSTATION_LOCK_FD" 2>/dev/null; }; then
  lock=$state_home/workstation/queue.lock
  if ! { mkdir -p "${lock%/*}" && exec 9>>"$lock"; }; then
    finish "REFUSED: could not open the machine lock $lock; nothing was run" 5
  fi
  flock -n 9 || finish "REFUSED: another workstation run holds the machine lock $lock ($(cat "$lock" 2>/dev/null)); nothing was run" 5
  echo "pid $$, await-submit.sh $recipe, since $(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$lock"
  export WORKSTATION_LOCK_FD=9
fi
# At most once per recipe and commit on this machine (mkdir is atomic).
mark=$state/ran/$recipe-$ready
if ! mkdir "$mark" 2>/dev/null; then
  finish "REFUSED: $recipe at $ready already ran on this machine ($mark); nothing was run" 5
fi

# ---- duration sensing: an observer beside the run, never a timeout ----
# The incident's text: identical for the same run and threshold, so publishing it twice is a
# no-op on the guarded record ("already published"), never a second report.
overrun_text() {  # <limit seconds> <stage>
  local mins=$(( expect_secs / 60 )) lim=$(( $1 / 60 ))
  ((mins)) || mins="<1"
  printf -- '---\nkind: workstation-overrun\nby: workstation\noperation: just submit %s\n---\n' "$recipe"
  printf '**Observed:** `%s` at `%s` (%s, branch `%s`) started %s and had not ended %s min later, %s x its declared upper estimate of %s min (expect= on its queue line). Run identity: %s at %s, started %s. Stage at the threshold: %s.\n' \
    "$recipe" "$ready" "${repo:-this repository}" "$branch" "$started" "$lim" "$factor" "$mins" "$recipe" "$ready" "$started" "$2"
  printf '**Expected:** the run ends and `just submit` archives its bundle on the evidence branch within the estimate.\n'
  printf '**Impact:** the workstation machine lock stays held, so every later queue entry of every repository served waits; downstream readback of this exact pin waits too. Nothing was killed, restarted, released, retagged or marked failed: this is an observation, not a scientific verdict.\n'
  printf '**Next safe diagnostic:** owner-only, on the workstation: read the waiter log for this run and the process tree under the runner; if the outcome is written and only finalisation is stuck, end only the stuck logger or helper and let the recipe archive (never rerun the pin to repair its wrapper); then confirm the bundle on the evidence branch. Repository side: wait for or read back the exact-pin evidence; do not dispatch, retag or rerun.\n'
  printf '**Uncertain:** whether the run is stalled or only slow; the estimate is a declaration, not a measurement. Clears on exact-pin evidence for %s at %s or a recorded disposition.\n' "$recipe" "$ready"
}
overrun_report() {  # <limit seconds>
  local out stage first incident hex crossing body tools rc attempt
  out=$(find target -mindepth 2 -maxdepth 4 -name outcome.txt -newer "$mark/started" 2>/dev/null | head -1)
  if [[ -n $out ]] && first=$(head -1 "$out" | tr -cd '[:alnum:][:space:][:punct:]' | cut -c1-160) \
     && [[ -n $first && $first != INCOMPLETE* ]]; then
    stage="measurements complete, outcome written in run directory $(basename "$(dirname "$out")") (outcome: $first); finalisation or publication pending"
  else
    stage="no outcome written yet: a suspected execution stall, or a slow run"
  fi
  say "OVERDUE: $recipe at $ready has run $(( $1 / 60 )) min, $factor x its upper estimate; $stage. Observation only: nothing is stopped."
  crossing=$(date -u -d "@$(( start_epoch + $1 ))" +%Y-%m-%dT%H%M%SZ)
  hex=$(printf 'workstation-overrun|%s|%s|%s|%s|%s' "${repo:-$name}" "$recipe" "$ready" "$started" "$factor" \
    | sha256sum | cut -c1-12)
  incident=$crossing-$hex.md
  mkdir -p "$state/incidents" && overrun_text "$1" "$stage" > "$state/incidents/$incident" \
    || { say "OVERDUE report could not be written locally"; return 0; }
  # the guarded incident record, from origin's default branch (never the checked-out pin's copy)
  tools=$(mktemp -d)
  local def; def=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/master)
  if mkdir -p "$tools/frontier/tools" \
     && git show "$def:frontier/tools/swarm.py" > "$tools/frontier/tools/swarm.py" 2>/dev/null; then
    for attempt in 1 2 3; do
      GIT_DIR=$(git rev-parse --absolute-git-dir) timeout 120 python3 -I \
        "$tools/frontier/tools/swarm.py" incidents record "$state/incidents/$incident" 2>&1 | sed 's/^/  /'
      rc=${PIPESTATUS[0]}
      ((rc == 0)) && { say "OVERDUE incident inscribed: swarm/incidents $incident"; rm -rf "$tools"; return 0; }
      sleep $(( attempt * ${AWAIT_SUBMIT_RETRY_SECS:-20} ))
    done
    say "OVERDUE incident NOT inscribed (kept at $state/incidents/$incident); falling back to the channel"
  else
    say "OVERDUE: no frontier/tools/swarm.py on $def, so no incident record; falling back to the channel"
  fi
  rm -rf "$tools"
  body=$(awk 'n >= 2 {print} /^---$/ {n++}' "$state/incidents/$incident" 2>/dev/null)
  notice "**Overdue (incident record unavailable):** $body"
}
overrun_watch() {  # <limit seconds>: sleep to the threshold, report once if the run is still on
  local until=$(( start_epoch + $1 )) poll=${AWAIT_SUBMIT_WATCH_POLL:-30} now
  while :; do
    [[ -e $mark/exit ]] && return 0
    kill -0 "$waiter_pid" 2>/dev/null || return 0
    now=$(date +%s)
    (( now >= until )) && break
    sleep $(( until - now < poll ? until - now : poll ))
  done
  overrun_report "$1"
}
watcher=""
stop_watcher() {  # the watcher and its sleep, so nothing outlives the run
  [[ -n $watcher ]] || return 0
  pkill -P "$watcher" 2>/dev/null; kill "$watcher" 2>/dev/null; wait "$watcher" 2>/dev/null
  watcher=""
}
trap stop_watcher EXIT

say "running: just submit $recipe${args[*]:+ ${args[*]}}"
started=$(date -u +%Y-%m-%dT%H:%M:%SZ)
start_epoch=$(date -u -d "$started" +%s)
printf '%s\n' "$started" > "$mark/started"
factor=${WORKSTATION_OVERRUN_FACTOR:-2}
[[ $factor =~ ^[1-9][0-9]*$ ]] || { say "WORKSTATION_OVERRUN_FACTOR=$factor is not a whole number; using 2"; factor=2; }
waiter_pid=$$
if [[ $expect_secs =~ ^[0-9]+$ ]]; then
  say "expected at most $(( expect_secs / 60 )) min ($expect_secs s); overdue after $(( factor * expect_secs / 60 )) min (observation only)"
  # the watcher holds neither the machine lock nor the console pipe: its output goes straight
  # to this waiter's log file, and the lock's descriptor is closed in it
  ( [[ ${WORKSTATION_LOCK_FD:-} =~ ^[0-9]+$ ]] && eval "exec ${WORKSTATION_LOCK_FD}>&-"
    exec 9>&-
    overrun_watch $(( factor * expect_secs )) ) </dev/null >>"$log" 2>&1 &
  watcher=$!
elif [[ $expect_secs == malformed ]]; then
  say "the queue line's expect= is malformed (units s, m, min or h are required): duration unknown, no watcher"
else
  say "no expect= on the queue line: duration unknown, no watcher"
fi
expect_note=""
[[ $expect_secs =~ ^[0-9]+$ ]] && expect_note=", expected at most $(( (expect_secs + 59) / 60 )) min (expect=${expect_secs}s)"
notice "**Started:** \`just submit $recipe\` at \`$ready\` ($branch), $started, on $(lscpu 2>/dev/null | sed -n 's/^Model name: *//p' | head -1)$expect_note. Its bundle is posted here when it ends; a failure is posted too."
if just submit "$recipe" "${args[@]}"; then
  rc=0
else
  rc=$?
fi
printf 'exit %s\nended %s\n' "$rc" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$mark/exit"
stop_watcher
if ((rc == 0)); then
  finish "RUN DONE: just submit $recipe exited 0" 0
else
  notice "**Failed:** \`just submit $recipe\` at \`$ready\` exited $rc, started $started, ended $(date -u +%Y-%m-%dT%H:%M:%SZ). The waiter's log on the workstation: \`$log\`. A bundle, if the recipe made one, is posted separately."
  finish "RUN FAILED: just submit $recipe exited $rc" 1
fi
