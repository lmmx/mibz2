#!/usr/bin/env bash
# Run the workstation queue: every entry in bench/workstation-queue.txt (as on origin's default
# branch) whose ready/<recipe> tag is set, once each, in order, through bench/await-submit.sh.
# Then suspend, unless --no-suspend. One runner can serve several repositories' queues at once.
#
#   just workstation-queue [--repo PATH]... [--no-suspend] [--hours N] [--wait H]
#
# Which repositories: each --repo PATH (repeatable), else the checkouts listed one absolute path
# a line in ${XDG_CONFIG_HOME:-~/.config}/workstation/repos (blank lines and # comments are
# ignored), else the current checkout only. Each repository keeps its own queue file, its own
# ready/<recipe> and hold/<recipe> tags on its own origin, its own evidence branch and channel:
# an entry runs in its own checkout through that repository's own bench/await-submit.sh (read
# from its origin's default branch) and its own `just submit`. Nothing is shared but the machine.
#
# An entry is a line "<recipe> <branch> [args=A,B] <what it measures>": the optional args= column
# is passed to the waiter as --args A,B (as wikidata-pq's queue uses it).
#
# --hours N waits up to N hours for each entry's ready tag (default 0: run what is ready
# now, and skip the rest). An entry that already ran here, or is on HOLD, is skipped.
#
# Sharing the machine: the repositories take turns, in the order listed. In its turn a
# repository runs at most one entry (it skips past entries that are not ready, on hold or
# already run), then the next repository has its turn, until every repository's list for the
# pass is done. So a busy repository can't starve another.
#
# After every attempt, reread queues and bulk ready/hold tags before fresh selection.
# Exact attempted pins are skipped from the first scan onward.
#
# --wait H keeps the queue open for new work: once nothing is left to run, it checks every
# origin every minute and runs any entry that becomes ready, until H hours pass with nothing
# new (H may be fractional, such as 1.5). Each run restarts that clock. An empty queue waits
# too, so it can be started before an entry is admitted. An entry refused at one commit (a
# dirty checkout, say) is not retried at that commit. Without --wait, nothing waits.
#
# What the log says while it waits: each repository's entries are classified at every check
# (pending between cooperative batches; runnable; attempted remotely and unended, missing evidence, failed or completed, from the
# evidence branch's receipts; ran here without a remote receipt; refused this run; held; not
# ready), and the log names a classification only when it changes: one summary per repository
# at the start, then each entry whose state moved and a fresh summary. An unchanged idle queue
# writes one heartbeat line every RUN_QUEUE_HEARTBEAT seconds (default 3600) instead of one line
# per entry per check. An origin that cannot be read is logged when it fails (or fails
# differently) and when it recovers, with the number of failed checks between.
#
# One repository's trouble never stops the others: a checkout that is missing, dirty or whose
# origin can't be read is logged and left out (for the run, or for that pass), and a failed
# recipe is logged and the turns go on. The exit status is 1 if any run failed, 5 if no
# repository could be served at all (or the lock is held), else 0.
#
# One run at a time on the machine: the runner holds an flock on
# ${XDG_STATE_HOME:-~/.local/state}/workstation/queue.lock for the whole run, and refuses to
# start while anything else holds it. bench/await-submit.sh and `just submit` take the same
# lock (or inherit this runner's), so a second runner, or a stray `just submit`, can't overlap
# a queue run. Any other runner on the machine shares the machine safely only if it takes the
# same lock.
#
# State, per the XDG Base Directory spec (nothing is written to the home directory itself),
# stays per repository, under ${XDG_STATE_HOME:-~/.local/state}/<repo>/workstation/, where
# <repo> is the name of the checkout's origin repository: each entry's log in logs/, and
# bench/await-submit.sh's once-per-commit markers in ran/. The run's own log is
# logs/workstation-queue-<stamp>.log there when one repository is served, and under
# ${XDG_STATE_HOME:-~/.local/state}/workstation/logs/ when a list of repositories is.
#
# Nothing here names a repository: the file is the same in every repository that uses it.
set -uo pipefail

if [[ "${RUN_QUEUE_COPY:-}" != 1 ]]; then
  tmp=$(mktemp /tmp/run-queue.XXXXXX.sh); cp "$0" "$tmp"
  RUN_QUEUE_COPY=1 exec bash "$tmp" "$@"
fi

suspend=1; hours=0; wait=0; repo_args=()
poll=${RUN_QUEUE_POLL:-60}  # seconds between checks under --wait
heartbeat=${RUN_QUEUE_HEARTBEAT:-3600}  # seconds between "no change" lines while waiting
while (($#)); do
  case $1 in
    --no-suspend) suspend=0 ;;
    --hours) hours=$2; shift ;;
    --wait) wait=$2; shift ;;
    --repo) repo_args+=("$2"); shift ;;
    *) echo "unknown option $1"; exit 2 ;;
  esac
  shift
done
[[ $poll =~ ^[1-9][0-9]*$ ]] || { echo "RUN_QUEUE_POLL must be positive seconds"; exit 2; }
[[ $heartbeat =~ ^[1-9][0-9]*$ ]] || { echo "RUN_QUEUE_HEARTBEAT must be positive seconds"; exit 2; }
wait_secs=$(awk -v h="$wait" 'BEGIN { if (h !~ /^[0-9]*\.?[0-9]+$/) exit 1; printf "%d", h * 3600 }') \
  || { echo "--wait takes a number of hours, such as 2 or 1.5"; exit 2; }

# State and config, per the XDG Base Directory spec (a relative path is ignored, as it says)
state_home=${XDG_STATE_HOME:-}
[[ $state_home == /* ]] || state_home=$HOME/.local/state
config_home=${XDG_CONFIG_HOME:-}
[[ $config_home == /* ]] || config_home=$HOME/.config
config=$config_home/workstation/repos

# The machine-wide lock, held (fd 9) until this runner exits; its children inherit it.
lock=$state_home/workstation/queue.lock
mkdir -p "${lock%/*}" || { echo "could not make ${lock%/*}"; exit 2; }
exec 9>>"$lock" || { echo "could not open $lock"; exit 2; }
if ! flock -n 9; then
  echo "REFUSED: another workstation run holds the machine lock $lock" \
       "($(cat "$lock" 2>/dev/null || echo "holder unknown")); nothing was run." \
       "Wait for it to end, or stop it first."
  exit 5
fi
echo "pid $$, run-queue.sh, since $(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$lock"
export WORKSTATION_LOCK_FD=9

# The repositories: --repo, else the config file, else the current checkout.
multi=1
if ((${#repo_args[@]})); then
  repos=("${repo_args[@]}")
elif [[ -f $config ]]; then
  mapfile -t repos < <(sed -e 's/[[:space:]]*#.*//' -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' "$config" | grep .)
else
  multi=0
  top=$(git rev-parse --show-toplevel 2>/dev/null) || { echo "not in a git checkout (and no --repo, nor $config)"; exit 2; }
  repos=("$top")
fi

# The name of a checkout's origin repository (the last part of its URL, less .git), and its
# owner/name (the last two parts; a scp-like git@host:owner/name URL counts its colon as a /)
origin_name() { local u; u=$(git -C "$1" remote get-url origin 2>/dev/null) || return 1
  u=${u%/}; u=${u%.git}; u=${u##*/}; [[ -n $u ]] && echo "$u"; }

if ((multi)); then
  log_dir=$state_home/workstation/logs
else
  name=$(origin_name "${repos[0]}") || { echo "${repos[0]} has no origin remote"; exit 2; }
  log_dir=$state_home/$name/workstation/logs
fi
mkdir -p "$log_dir" || { echo "could not make $log_dir"; exit 2; }
log=$log_dir/workstation-queue-$(date -u +%Y%m%dT%H%M%SZ).log
exec > >(tee -a "$log" 9>&-) 2>&1
say() { echo "[$(date -u +%H:%M:%S)] $*"; }
indent() { awk '{printf "  %s %s", $1, $2; if ($3 != "-") printf " args=%s", $3; if ($4 != "") printf " %s", $4; print ""}'; }

# Per repository i: its checkout, name, state directory, origin's default branch, waiter
# (a copy of its bench/await-submit.sh from that branch), queue entries, and this pass's to-do.
R_DIR=(); R_NAME=(); R_STATE=(); R_BRANCH=(); R_WAITER=(); R_ENTRIES=(); R_TODO=(); R_TAGS=(); R_ATTEMPTED=(); R_QUEUE=()
# Diagnostics: each entry's classification at the last check (R_DIAG, a file new_entries writes
# from its subshell), what the log last said (R_SEEN), and an unreadable origin's error, since
# when and how many checks have failed (R_ERR, R_FAILING, R_FAIL_SINCE, R_FAILS).
R_DIAG=(); R_SEEN=(); R_ERR=(); R_FAILING=(); R_FAIL_SINCE=(); R_FAILS=()
summary=(); worst=0; ran=0; served=0; declare -A tried=() seen=() pending=() allowance=() passed=()
# Cooperative boundaries (bench/cooperative/LIFECYCLE.md): a fresh entry chosen over another
# fresh one may be passed over at most this many boundaries before it goes first.
max_passover=${RUN_QUEUE_MAX_PASSOVER:-3}
[[ $max_passover =~ ^[0-9]+$ ]] || { echo "RUN_QUEUE_MAX_PASSOVER must be a count"; exit 2; }
label() { ((multi)) && printf '[%s] ' "${R_NAME[$1]}"; return 0; }
refuse_repo() { say "REFUSED: $1"; summary+=("$1"); }

for path in "${repos[@]}"; do
  if [[ $path != /* ]]; then refuse_repo "$path: not an absolute path; left out"; continue; fi
  if ! dir=$(git -C "$path" rev-parse --show-toplevel 2>/dev/null); then
    refuse_repo "$path: not a git checkout; left out"; continue
  fi
  if ! name=$(origin_name "$dir"); then refuse_repo "$dir: no origin remote; left out"; continue; fi
  if [[ -n ${seen[$name]:-} ]]; then
    refuse_repo "$dir: $name is already served from ${seen[$name]}; left out"; continue
  fi
  if [[ -n "$(git -C "$dir" status --porcelain)" ]]; then
    git -C "$dir" status --short
    if ((multi)); then
      refuse_repo "$name: the checkout $dir has uncommitted changes; none of its entries were run"
    else
      say "REFUSED: the checkout has uncommitted changes; nothing was run"
    fi
    continue
  fi
  # origin's default branch: as the clone recorded it, else as origin says, else master
  branch=$(git -C "$dir" symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null)
  branch=${branch#origin/}
  [[ -n $branch ]] || branch=$(git -C "$dir" ls-remote --symref origin HEAD 2>/dev/null \
    | awk '$1 == "ref:" {sub("refs/heads/", "", $2); print $2; exit}')
  [[ -n $branch ]] || branch=master
  i=${#R_DIR[@]}
  seen[$name]=$dir
  R_DIR[i]=$dir; R_NAME[i]=$name; R_STATE[i]=$state_home/$name/workstation; R_BRANCH[i]=$branch
  R_WAITER[i]=$(mktemp /tmp/await-submit.XXXXXX.sh); R_ENTRIES[i]=""; R_TODO[i]=""
  R_DIAG[i]=$(mktemp /tmp/run-queue-state.XXXXXX)
done
((multi)) && say "serving ${#R_DIR[@]} of ${#repos[@]} repositories (machine lock $lock)"

# Read repository i's queue and waiter afresh from its origin's default branch. On failure,
# R_ERR[i] says why; the caller decides whether to log it (once per distinct failure).
read_queue() {
  local i=$1 queue evidence attempts rc
  R_ERR[i]=""
  cd "${R_DIR[i]}" || { R_ERR[i]="could not enter ${R_DIR[i]}"; return 1; }
  timeout 60 git fetch --quiet origin "${R_BRANCH[i]}" 2>/dev/null \
    || { R_ERR[i]="could not fetch ${R_BRANCH[i]}"; return 1; }
  queue=$(git show "origin/${R_BRANCH[i]}:bench/workstation-queue.txt" 2>/dev/null) \
    || { R_ERR[i]="no queue on ${R_BRANCH[i]}"; return 1; }
  git show "origin/${R_BRANCH[i]}:bench/await-submit.sh" > "${R_WAITER[i]}" 2>/dev/null \
    || { R_ERR[i]="no bench/await-submit.sh on ${R_BRANCH[i]}"; return 1; }
  # grep exits 1 on a queue of comments only; that is an empty queue, not a failure
  # each entry as "recipe branch args", args being - when the line has no args= column
  R_TAGS[i]=$(timeout 60 git ls-remote origin 'refs/tags/ready/*' 'refs/tags/hold/*' refs/heads/evidence 2>/dev/null) \
    || { R_ERR[i]="unknown tag state (could not list origin's ready/hold tags)"; return 1; }
  R_ATTEMPTED[i]=""
  evidence=$(awk '$2=="refs/heads/evidence" {print $1}' <<<"${R_TAGS[i]}")
  if [[ -n $evidence ]]; then
    timeout 60 git fetch --quiet --no-tags origin "$evidence" 2>/dev/null \
      || { R_ERR[i]="could not fetch the evidence branch's receipts"; return 1; }
    attempts=$(git grep -h '' "$evidence" -- 'receipts/*/*/started.json' \
      'receipts/*/*/ended.json' 'receipts/*/*/evidence.json'); rc=$?
    ((rc <= 1)) || { R_ERR[i]="could not read the evidence branch's receipts"; return 1; }
    # One line per attempted exact pin, "recipe pin class", from its latest attempt: unended
    # (no ended receipt), failed (ended non-zero), missing-evidence (ended 0, no evidence
    # receipt) or completed. A malformed started receipt fails closed, as before; a malformed
    # ended or evidence receipt only leaves its attempt unended (still never retried).
    R_ATTEMPTED[i]=$(python3 -I -c 'import json,re,sys
data=sys.stdin.read().strip()
att={}
while data:
 r,n=json.JSONDecoder().raw_decode(data)
 data=data[n:].strip()
 ev=r.get("event") if isinstance(r,dict) else None
 if ev=="started":
  if not isinstance(r.get("pin"),str) or not re.fullmatch(r"[0-9a-f]{40}", r["pin"]) or not isinstance(r.get("recipe"),str) or not re.fullmatch(r"[A-Za-z0-9_.-]+", r["recipe"]): raise ValueError("malformed started receipt")
  att.setdefault(str(r.get("attempt","")),{}).update(recipe=r["recipe"],pin=r["pin"])
 elif ev in ("ended","evidence") and isinstance(r.get("attempt"),str):
  a=att.setdefault(r["attempt"],{})
  if ev=="evidence": a["evidence"]=True
  elif isinstance(r.get("exit"),int) and not isinstance(r.get("exit"),bool): a["exit"]=r["exit"]
latest={}
for k in sorted(att):
 a=att[k]
 if "pin" in a: latest[(a["recipe"],a["pin"])]=a
for (recipe,pin),a in latest.items():
 if "exit" not in a: c="unended"
 elif a["exit"]!=0: c="failed"
 elif a.get("evidence"): c="completed"
 else: c="missing-evidence"
 print(recipe,pin,c)' <<<"$attempts") || { R_ERR[i]="malformed started receipt on the evidence branch"; return 1; }
  fi
  R_QUEUE[i]=$queue
  R_ENTRIES[i]=$( { grep -v '^[[:space:]]*#' <<<"$queue" || true; } \
    | awk 'NF>=2 {a = "-"; for (k=3; k<=4 && k<=NF; k++) if ($k ~ /^args=./) a=substr($k,6); print $1, $2, a}')
}
# The commit ready/<recipe> names, or nothing when it is unset or hold/<recipe> is set
# (run in the repository's checkout).
ready_of() {
  awk -v h="refs/tags/hold/$1" -v p="refs/tags/ready/$1^{}" -v r="refs/tags/ready/$1" \
      '$2==h {held=1} $2==p {pk=$1} $2==r {pl=$1}
       END {if (!held) print (pk ? pk : pl)}' <<<"${R_TAGS[$2]}"
}
# Repository i's entries whose ready tag is set, with no hold, at a commit not yet run on this
# machine (no marker in its ran/, which the waiter makes just before a run), not attempted
# remotely (a started receipt on the evidence branch), and not already tried at that commit by
# this queue run. Every entry, runnable or not, is also classified into R_DIAG[i] as
# "recipe state pin" (pin - when there is no ready pin), for report_states to log on change.
new_entries() {
  local i=$1 recipe branch args ready cls mark
  : > "${R_DIAG[i]}"
  cd "${R_DIR[i]}" || return 0
  while read -r recipe branch args; do
    [[ -z "$recipe" ]] && continue
    ready=$(ready_of "$recipe" "$i")
    if [[ -z "$ready" ]]; then
      if awk -v h="refs/tags/hold/$recipe" '$2==h {f=1} END {exit !f}' <<<"${R_TAGS[i]}"; then
        note_state "$i" "$recipe" held -
      else
        note_state "$i" "$recipe" not-ready -
      fi
      continue
    fi
    mark=${R_STATE[i]}/ran/$recipe-$ready
    if [[ ! -f $mark/resumable ]]; then
      cls=$(awk -v r="$recipe" -v p="$ready" '$1==r && $2==p {print $3; exit}' <<<"${R_ATTEMPTED[i]}")
      if [[ -n $cls ]]; then note_state "$i" "$recipe" "$cls" "$ready"; continue; fi
      if [[ -e $mark ]]; then note_state "$i" "$recipe" ran-here "$ready"; continue; fi
    fi
    if [[ -n "${tried[$i $recipe-$ready]:-}" ]]; then
      note_state "$i" "$recipe" refused "$ready"; continue
    fi
    if [[ -f $mark/resumable ]]; then
      note_state "$i" "$recipe" pending "$ready"
    else
      note_state "$i" "$recipe" runnable "$ready"
    fi
    echo "$recipe $branch $args $ready"
  done <<<"${R_ENTRIES[i]}"
}
note_state() { printf '%s %s %s\n' "$2" "$3" "$4" >> "${R_DIAG[$1]}"; }
# The order and wording of the classifications, most actionable first.
STATES="pending runnable unended missing-evidence failed completed ran-here refused held not-ready"
# "2 runnable, 1 unended, ..." for "recipe state pin" lines on stdin (zero counts omitted).
summarize_states() {
  awk -v order="$STATES" '
    function name(x) {
      return x == "pending" ? "pending between cooperative batches" : x == "missing-evidence" ? "missing evidence" : x == "ran-here" ? "ran here without a remote receipt" \
        : x == "refused" ? "refused this run" : x == "not-ready" ? "not ready" : x }
    NF >= 2 {n[$2]++}
    END { k = split(order, o, " "); s = ""
          for (j = 1; j <= k; j++) if (n[o[j]]) s = s (s == "" ? "" : ", ") n[o[j]] " " name(o[j])
          print (s == "" ? "no entries" : s) }'
}
# What each attention-worthy state asks of a reader (nothing here ever retries an attempted pin).
state_advice() {
  case $1 in
    unended) echo "started with no end receipt: inspect the run and its publication; never retried" ;;
    missing-evidence) echo "ended 0 with no evidence receipt: recover the publication; never retried" ;;
    failed) echo "ended non-zero (exact-pin outcome in its receipts); never retried" ;;
    *) return 1 ;;
  esac
}
# Log repository i's classifications when they differ from what the log last said: at the
# first check, a summary and the attention-worthy entries by name; later, each entry whose state
# or pin moved, then the new summary. An unchanged check logs nothing (0 if it logged).
report_states() {
  local i=$1 cur st names advice
  cur=$(sort -u "${R_DIAG[i]}")
  if [[ -z ${R_SEEN[i]+set} ]]; then
    say "$(label "$i")state: $(summarize_states <<<"$cur")"
    for st in unended missing-evidence failed; do
      names=$(awk -v s="$st" '$2 == s {printf "%s%s@%s", sep, $1, substr($3, 1, 12); sep = ", "}' <<<"$cur")
      [[ -n $names ]] || continue
      advice=$(state_advice "$st")
      say "$(label "$i")  ${st/-/ } ($advice): $names"
    done
  elif [[ $cur != "${R_SEEN[i]}" ]]; then
    awk 'function show(s, p) { return p == "-" ? s : s "@" substr(p, 1, 12) }
         NR == FNR { if (NF >= 2) prev[$1] = show($2, $3); next }
         NF >= 2 { cur[$1] = show($2, $3) }
         END { for (r in prev) if (!(r in cur)) print r ": " prev[r] " -> left the queue"
               for (r in cur) if (!(r in prev)) print r ": new in the queue, " cur[r]
                 else if (prev[r] != cur[r]) print r ": " prev[r] " -> " cur[r] }' \
      <(printf '%s\n' "${R_SEEN[i]}") <(printf '%s\n' "$cur") | sort \
      | while IFS= read -r line; do say "$(label "$i")  $line"; done
    say "$(label "$i")state: $(summarize_states <<<"$cur")"
  else
    R_SEEN[i]=$cur
    return 1
  fi
  R_SEEN[i]=$cur
  return 0
}
# Repository i's origin could not be read at this check: log it only when it starts failing or
# fails differently; report_recovery logs its return.
report_failure() {
  local i=$1 err=${R_ERR[$1]:-its origin could not be read}
  if [[ ${R_FAILING[i]:-} != "$err" ]]; then
    say "$(label "$i")$err; left out of this pass (logged again only if it changes or recovers)"
    R_FAILING[i]=$err; R_FAIL_SINCE[i]=$(date -u +%H:%M:%S); R_FAILS[i]=0
  fi
  R_FAILS[i]=$(( ${R_FAILS[i]:-0} + 1 ))
}
report_recovery() {
  local i=$1
  [[ -n ${R_FAILING[i]:-} ]] || return 0
  say "$(label "$i")origin read again, after ${R_FAILS[i]} failed check$( ((R_FAILS[i] == 1)) || echo s) since ${R_FAIL_SINCE[i]} (${R_FAILING[i]})"
  R_FAILING[i]=""; R_FAILS[i]=0
}
# Run one "recipe branch args [ready]" line of repository i through its waiter; 0 if it ran.
run_one() {
  local i=$1 recipe branch args ready rc what with=()
  read -r recipe branch args ready <<<"$2"
  [[ -n $args && $args != - ]] && with=(--args "$args")
  [[ -z "$recipe" ]] && return 1
  cd "${R_DIR[i]}" || { summary+=("$(label "$i")$recipe: refused: could not enter ${R_DIR[i]}"); return 1; }
  [[ -z "$ready" ]] && ready=$(ready_of "$recipe" "$i")
  [[ -n "$ready" ]] && tried[$i $recipe-$ready]=1
  local entry="$recipe $branch $args $ready" was_pending=0 had_pending=0
  [[ -n ${pending[$i]:-} ]] && had_pending=1
  grep -Fxq "$entry" <<<"${pending[$i]:-}" && was_pending=1
  say "== $(label "$i")$recipe ($branch)"
  # stdin from /dev/null, so that nothing the run starts can read this loop's entries
  WORKSTATION_QUEUE_ARGS=$args WORKSTATION_EXPECTED_PIN=$ready AWAIT_SUBMIT_COPY=1 bash "${R_WAITER[i]}" "$recipe" "$branch" --no-suspend --hours 0 "${with[@]}" </dev/null
  rc=$?
  # Admission versus advancement: a fresh experiment admitted while others were pending
  # spends the allowance whether it completes or yields; advancing a pending experiment
  # (oldest first, then to the back) restores one fresh admission. A refusal measured
  # nothing and changes neither.
  if ((rc == 0 || rc == 1 || rc == 75)); then
    pending[$i]=$(grep -Fxv "$entry" <<<"${pending[$i]:-}" || true)
    if ((rc == 75)) && [[ -f ${R_STATE[i]}/ran/$recipe-$ready/resumable ]]; then
      unset 'tried[$i $recipe-$ready]'
      pending[$i]="${pending[$i]:+${pending[$i]}$'\n'}$entry"
      ran=1
    fi
    if ((was_pending || !had_pending)); then allowance[$i]=1; else allowance[$i]=0; fi
    unset 'passed[$i $recipe-$ready]'
  fi
  case $rc in
    75) what="yielded: archived balanced batch" ;;
    0) what="ran: passed" ;; 1) what="ran: failed" ;; 3) what="on hold: not run" ;;
    4) what="not ready: not run" ;; 5) what="refused: not run" ;; *) what="exit $rc" ;;
  esac
  summary+=("$(label "$i")$recipe: $what")
  (( rc == 1 )) && worst=1
  (( rc == 0 || rc == 1 )) || return 1
  ran=1
}
# A single fresh dispatch per turn. Advance the cursor after refusals too, and
# refresh every repository before selecting again; no network activity during a run.
# Seconds one turn of an entry is expected to occupy the machine: a cooperative plan's
# registered batch_seconds at the ready pin, else the queue line's expect=, else unknown (long).
estimate_of() {
  local i=$1 recipe=$2 ready=$3 v
  v=$(git -C "${R_DIR[i]}" show "$ready:bench/cooperative/$recipe.json" 2>/dev/null \
    | python3 -I -c 'import json,sys
try:
    v = json.load(sys.stdin).get("batch_seconds")
    print(int(v) if isinstance(v, (int, float)) and v > 0 else "")
except Exception:
    print("")' 2>/dev/null)
  if [[ -z $v ]]; then
    v=$(awk -v r="$recipe" '!/^[[:space:]]*#/ && $1 == r {
          for (k = 3; k <= 5 && k <= NF; k++) if ($k ~ /^expect=/) {print substr($k, 8); exit} exit }' \
        <<<"${R_QUEUE[i]}" | awk '{
          if (match($0, /^[0-9]+(\.[0-9]+)?/)) { n = substr($0, 1, RLENGTH); u = substr($0, RLENGTH + 1) } else exit
          m = (u == "s") ? 1 : (u == "m" || u == "min") ? 60 : (u == "h") ? 3600 : 0
          if (m && n > 0) printf "%d\n", n * m + 0.5 }')
  fi
  echo "${v:-999999999}"
}
# At a cooperative boundary, the fresh entry to admit: one passed over max_passover times
# first (in queue order), else the shortest estimate (queue order breaks ties; an unknown
# estimate counts as long). Nothing here grants more than one admission.
choose_fresh() {
  local i=$1 recipe branch args ready best="" best_s="" s
  while read -r recipe branch args ready; do
    [[ -n $recipe ]] || continue
    grep -Fxq "$recipe $branch $args $ready" <<<"${pending[$i]:-}" && continue
    if (( ${passed[$i $recipe-$ready]:-0} >= max_passover )); then
      echo "$recipe $branch $args $ready"; return
    fi
    s=$(estimate_of "$i" "$recipe" "$ready")
    if [[ -z $best ]] || (( s < best_s )); then best="$recipe $branch $args $ready"; best_s=$s; fi
  done <<<"${R_TODO[i]}"
  echo "$best"
}
# Every other eligible fresh entry at this boundary was passed over once more.
note_passed() {
  local i=$1 chosen=$2 recipe branch args ready
  while read -r recipe branch args ready; do
    [[ -n $recipe && "$recipe $branch $args $ready" != "$chosen" ]] || continue
    grep -Fxq "$recipe $branch $args $ready" <<<"${pending[$i]:-}" && continue
    passed[$i $recipe-$ready]=$(( ${passed[$i $recipe-$ready]:-0} + 1 ))
  done <<<"${R_TODO[i]}"
}
# Pending cooperative attempts survive a runner restart: every eligible entry whose exact
# attempt marker is resumable is pending, oldest resumable marker first.
reconstruct_pending() {
  local i=$1 recipe branch args ready mark found=""
  while read -r recipe branch args ready; do
    [[ -n $recipe ]] || continue
    mark=${R_STATE[i]}/ran/$recipe-$ready
    [[ -f $mark/resumable ]] || continue
    grep -Fxq "$recipe $branch $args $ready" <<<"${pending[$i]:-}" && continue
    found+="$(stat -c %Y "$mark/resumable") $recipe $branch $args $ready"$'\n'
  done <<<"${R_TODO[i]}"
  [[ -n $found ]] || return 0
  while read -r _ recipe branch args ready; do
    [[ -n $recipe ]] || continue
    pending[$i]="${pending[$i]:+${pending[$i]}$'\n'}$recipe $branch $args $ready"
    say "$(label "$i")resuming pending cooperative attempt $recipe@${ready:0:12}"
  done < <(sort -n <<<"$found")
}
# A pending attempt that stopped being eligible between batches gets an explicit, once-only
# suspended receipt (held, moved or removed); its marker stays resumable at the same pin only.
suspend_stale() {
  local i=$1 recipe branch args ready mark reason now_ready rec sh attempt
  while read -r recipe branch args ready; do
    [[ -n $recipe ]] || continue
    grep -Fxq "$recipe $branch $args $ready" <<<"${R_TODO[i]}" && continue
    pending[$i]=$(grep -Fxv "$recipe $branch $args $ready" <<<"${pending[$i]}" || true)
    mark=${R_STATE[i]}/ran/$recipe-$ready
    [[ -f $mark/resumable && ! -e $mark/suspended ]] || continue
    now_ready=$(ready_of "$recipe" "$i")
    if awk -v r="refs/tags/hold/$recipe" '$2==r {f=1} END {exit !f}' <<<"${R_TAGS[i]}"; then
      reason=held
    elif ! awk -v r="$recipe" -v b="$branch" '$1==r && $2==b {f=1} END {exit !f}' <<<"${R_ENTRIES[i]}"; then
      reason=removed
    elif [[ -n $now_ready && $now_ready != "$ready" ]]; then
      reason=moved
    else
      continue
    fi
    say "$(label "$i")$recipe@${ready:0:12} suspended between batches ($reason); resumable at the same pin only"
    summary+=("$(label "$i")$recipe: suspended ($reason)")
    : > "$mark/suspended"
    [[ -f $mark/receipt ]] || continue
    read -r attempt _ < "$mark/receipt"
    sh=$(mktemp /tmp/receipt.XXXXXX.sh); rec=$(mktemp)
    if (cd "${R_DIR[i]}" && git show "origin/${R_BRANCH[i]}:bench/receipt.sh" > "$sh" \
        && [[ $(bash "$sh" meta receipts) == evidence ]] \
        && bash "$sh" json schema:int=1 event=suspended attempt="$attempt" recipe="$recipe" \
             pin="$ready" reason="$reason" ready_now="$now_ready" \
             at="$(date -u +%Y-%m-%dT%H:%M:%SZ)" note="observed by run-queue.sh at a batch boundary" > "$rec" \
        && timeout 120 bash "$sh" publish "$attempt" suspended "$rec"); then
      say "$(label "$i")receipt: published receipts/$attempt/suspended.json"
    else
      say "$(label "$i")receipt: suspended.json not published (kept locally in $mark/suspended)"
    fi
    rm -f "$sh" "$rec"
  done <<<"${pending[$i]:-}"
}
cursor=0
run_pass() {
  local offset i line found
  while :; do
    found=0
    for ((offset=0; offset<${#R_DIR[@]}; offset++)); do
      i=$(( (cursor + offset) % ${#R_DIR[@]} ))
      [[ -n ${R_TODO[i]} ]] || continue
      line=${R_TODO[i]%%$'\n'*}
      # At most one other recipe between a long job's batches. Only choose the
      # pending pin if it is still freshly eligible (holds/removal always win).
      eligible_pending=$(grep -Fx -f <(printf '%s\n' "${R_TODO[i]}") <<<"${pending[$i]:-}" | head -1)
      if [[ -n $eligible_pending ]]; then
        if [[ ${allowance[$i]:-0} == 0 ]]; then
          line=$eligible_pending
        else
          other=$(choose_fresh "$i")
          line=${other:-$eligible_pending}
        fi
        note_passed "$i" "$line"
      fi
      run_one "$i" "$line" || true
      cursor=$(( (i + 1) % ${#R_DIR[@]} ))
      found=1
      break
    done
    ((found)) || break
    gather_new "after attempt:" || break
  done
}
# Read every repository afresh; set each R_TODO to its new entries. 0 if any has something new.
gather_new() {
  local i any=1
  for i in "${!R_DIR[@]}"; do
    R_TODO[i]=""
    read_queue "$i" || { report_failure "$i"; continue; }
    report_recovery "$i"
    R_TODO[i]=$(new_entries "$i")
    report_states "$i" && heard=$(date +%s)
    suspend_stale "$i"
    reconstruct_pending "$i"
    if [[ -n ${R_TODO[i]} ]]; then
      any=0; say "$1 $(label "$i")new on origin:"; indent <<<"${R_TODO[i]}"
    fi
  done
  return $any
}

# The first pass: every entry of every repository's queue, through its waiter.
for i in "${!R_DIR[@]}"; do
  if ! read_queue "$i"; then
    say "$(label "$i")${R_ERR[i]}"
    ((multi)) || exit 5
    refuse_repo "${R_NAME[i]}: its queue could not be read; none of its entries were run"
    continue
  fi
  served=1
  if [[ -z "${R_ENTRIES[i]}" ]]; then
    say "$(label "$i")the queue is empty: nothing to run"
  else
    say "$(label "$i")queue:"; indent <<<"${R_ENTRIES[i]}"
  fi
  R_TODO[i]=$(new_entries "$i")
  report_states "$i"
  reconstruct_pending "$i"
done
if ! ((served)); then
  say "no repository could be served: nothing was run"
  for s in "${summary[@]}"; do say "  $s"; done
  exit 5
fi
run_pass

# Preserve --hours as a shared readiness window, without sleeping on absent
# entries ahead of runnable work. --wait remains an idle window reset by progress.
hours_secs=$(awk -v h="$hours" 'BEGIN {if (h !~ /^[0-9]*\.?[0-9]+$/) exit 1; printf "%d", h*3600}') || exit 2
(( hours_secs > wait_secs )) && wait_secs=$hours_secs
# --wait: keep checking every origin until H hours pass with nothing new to run.
if (( wait_secs > 0 )); then
  deadline=$(( $(date +%s) + wait_secs ))
  say "waiting up to $wait h for new work (checking origin every $(( poll / 60 )) min; a change is logged when seen, else a line every $(( heartbeat / 60 )) min)"
  heard=$(date +%s); quiet_from=$heard
  while (( $(date +%s) < deadline )); do
    remaining=$((deadline - $(date +%s)))
    delay=$poll; ((delay > remaining)) && delay=$remaining
    sleep "$delay"
    before=$heard
    if ! gather_new ""; then
      if (( heard != before )); then
        quiet_from=$heard
      elif (( $(date +%s) - heard >= heartbeat )); then
        heard=$(date +%s)
        say "no change since $(date -u -d "@$quiet_from" +%H:%M:%S): nothing runnable; checking origin every $(( poll / 60 )) min until $(date -u -d "@$deadline" +%H:%M:%S 2>/dev/null || echo "the deadline")"
        for i in "${!R_DIR[@]}"; do
          if [[ -n ${R_FAILING[i]:-} ]]; then
            say "$(label "$i")  origin unreadable since ${R_FAIL_SINCE[i]} (${R_FAILS[i]} checks): ${R_FAILING[i]}"
          elif [[ -n ${R_SEEN[i]+set} ]]; then
            say "$(label "$i")  state: $(summarize_states <<<"${R_SEEN[i]}")"
          fi
        done
      fi
      continue
    fi
    run_pass
    deadline=$(( $(date +%s) + wait_secs ))
    heard=$(date +%s); quiet_from=$heard
    say "waiting up to $wait h more for new work"
  done
  say "nothing new for $wait h: done waiting"
fi

for i in "${!R_DIR[@]}"; do
  b=${R_BRANCH[i]}
  git -C "${R_DIR[i]}" checkout --quiet "$b" 2>/dev/null \
    && git -C "${R_DIR[i]}" merge --quiet --ff-only "origin/$b" 2>/dev/null
  rm -f "${R_WAITER[i]}" "${R_DIAG[i]}"
  [[ -n ${R_SEEN[i]+set} ]] && summary+=("$(label "$i")queue state: $(summarize_states <<<"${R_SEEN[i]}")")
done
say "summary:"; for s in "${summary[@]}"; do say "  $s"; done
if ((suspend)); then
  say "suspending in 30 s (Ctrl-C to cancel)"; sleep 30
  systemctl suspend || say "systemctl suspend failed"
fi
exit $worst
