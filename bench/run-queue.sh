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
# While it waits, what it says changes only when the picture does: an entry's state (completed
# with evidence, failed, ended without evidence, unended, attempted here unpublished, held, not
# ready, runnable) when first seen terminal and at each change, an unreadable origin once per
# reason and at recovery, and one "idle, nothing runnable:" count line when it changes or
# every RUN_QUEUE_HEARTBEAT seconds (default 1800).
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
# Housing: where ${XDG_CONFIG_HOME:-~/.config}/workstation/housing (or WORKSTATION_HOUSING) selects
# a container backend, each repository's waiter runs its experiments in it (bench/podman/README.md).
# A repository whose default branch has no bench/podman/housing.py cannot honour that, so its
# entries are refused, never run natively instead.
#
# The waiting probe: --waiting-probe answers, for the cooperative batch runner at a batch that ran
# past its batch_seconds, whether any other entry is waiting for the machine. It reads the same
# repositories (WORKSTATION_QUEUE_REPOS, one checkout a line) as the runner that started it,
# afresh (fetching each origin, as at a boundary), takes no lock and runs no recipe, and leaves
# out the attempt asking (WORKSTATION_QUEUE_CURRENT, "checkout recipe pin"). It prints each
# runnable entry of the asking repository ("repository recipe pin") and a count of any other
# repository's, and exits 0; it exits 1 with no output when none is runnable, and 2 when a
# repository cannot be read. It starts without the runner's memory of this run's refusals, so
# an entry refused this run still counts as waiting (it errs towards the allowance). Each
# run is given the command as WORKSTATION_WAITING_PROBE (frontier/OPERATIONS.md).
#
# The exploratory lane (owner sign-off, 21 December 2026; frontier/OPERATIONS.md): an entry whose
# row carries lane=exploratory is labelled so in this runner's log and summary. Its waiter admits it
# by bench/exploratory.py's rule instead of the production validation, resets the checkout to a
# clean copy of the pin before and after the run, and labels its receipts and archive; this runner
# does not count what that run leaves in the checkout as the dirt it refuses further runs for. Holds,
# the one-run-at-a-time lock, the turn order and every allowance apply to it exactly as to any entry.
# Nothing here names a repository: the file is the same in every repository that uses it.
set -uo pipefail

if [[ "${RUN_QUEUE_COPY:-}" != 1 ]]; then
  tmp=$(mktemp /tmp/run-queue.XXXXXX.sh); cp "$0" "$tmp"
  RUN_QUEUE_COPY=1 exec bash "$tmp" "$@"
fi

suspend=1; hours=0; wait=0; repo_args=(); probe=0
poll=${RUN_QUEUE_POLL:-60}  # seconds between checks under --wait
heartbeat=${RUN_QUEUE_HEARTBEAT:-1800}  # seconds between unchanged idle summaries under --wait
while (($#)); do
  case $1 in
    --no-suspend) suspend=0 ;;
    --hours) hours=$2; shift ;;
    --wait) wait=$2; shift ;;
    --repo) repo_args+=("$2"); shift ;;
    --waiting-probe) probe=1 ;;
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
# The housing backend the owner selected (bench/podman/README.md); native when unset.
housing=${WORKSTATION_HOUSING:-$(sed -n 's/^[[:space:]]*backend[[:space:]]*=[[:space:]]*\([A-Za-z]*\).*/\1/p' \
  "$config_home/workstation/housing" 2>/dev/null | tail -1)}
housing=${housing:-native}

# The machine-wide lock, held (fd 9) until this runner exits; its children inherit it.
# (The waiting probe runs under a runner that holds it, and only reads: it takes none.)
lock=$state_home/workstation/queue.lock
if ((probe)); then
  :
else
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
fi

# The repositories: --repo, else the config file, else the current checkout.
multi=1
if ((probe)); then
  mapfile -t repos < <(grep . <<<"${WORKSTATION_QUEUE_REPOS:-}")
  ((${#repos[@]})) || { echo "--waiting-probe needs WORKSTATION_QUEUE_REPOS" >&2; exit 2; }
elif ((${#repo_args[@]})); then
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
if ((probe)); then
  # the answer alone on stdout; anything said goes to stderr, and no log is written
  exec 3>&1 1>&2
else
mkdir -p "$log_dir" || { echo "could not make $log_dir"; exit 2; }
log=$log_dir/workstation-queue-$(date -u +%Y%m%dT%H%M%SZ).log
exec > >(tee -a "$log" 9>&-) 2>&1
fi
say() { echo "[$(date -u +%H:%M:%S)] $*"; }
obs=$(mktemp /tmp/run-queue-states.XXXXXX)
indent() { awk '{printf "  %s %s", $1, $2; if ($3 != "-") printf " args=%s", $3; if ($4 != "") printf " %s", $4; print ""}'; }

# Per repository i: its checkout, name, state directory, origin's default branch, waiter
# (a copy of its bench/await-submit.sh from that branch), queue entries, and this pass's to-do.
R_DIR=(); R_NAME=(); R_STATE=(); R_BRANCH=(); R_WAITER=(); R_ENTRIES=(); R_TODO=(); R_TAGS=(); R_ATTEMPTED=(); R_RECEIPTS=(); R_QUEUE=(); R_COUNTS=(); R_ERR=(); R_ERRN=(); R_EVSHA=(); R_RECEIPT_CACHE=(); R_DIRTY=()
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
  if ((!probe)) && [[ -n "$(git -C "$dir" status --porcelain)" ]]; then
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
  R_WAITER[i]=$(mktemp /tmp/await-submit.XXXXXX.sh); R_ENTRIES[i]=""; R_TODO[i]=""; R_DIRTY[i]=0
done
((multi && !probe)) && say "serving ${#R_DIR[@]} of ${#repos[@]} repositories (machine lock $lock)"
[[ $housing == native ]] || say "housing: $housing (each repository's waiter runs its experiments housed)"

# Read repository i's queue and waiter afresh from its origin's default branch. On failure the
# reason is left in rq_err for the caller, which reports a failure once and its recovery.
read_queue() {
  local i=$1 queue evidence
  rq_err=""
  if (( ${R_DIRTY[i]:-0} )); then
    rq_err="checkout ${R_DIR[i]} was left dirty by an earlier recipe"
    return 1
  fi
  cd "${R_DIR[i]}" || { rq_err="could not enter ${R_DIR[i]}"; return 1; }
  timeout 60 git fetch --quiet origin "${R_BRANCH[i]}" 2>"$obs.err" \
    || { rq_err="could not fetch ${R_BRANCH[i]}$(first_err)"; return 1; }
  queue=$(git show "origin/${R_BRANCH[i]}:bench/workstation-queue.txt") \
    || { rq_err="no queue on ${R_BRANCH[i]}"; return 1; }
  git show "origin/${R_BRANCH[i]}:bench/await-submit.sh" > "${R_WAITER[i]}" \
    || { rq_err="no bench/await-submit.sh on ${R_BRANCH[i]}"; return 1; }
  # grep exits 1 on a queue of comments only; that is an empty queue, not a failure
  # each entry as "recipe branch args", args being - when the line has no args= column
  R_TAGS[i]=$(timeout 60 git ls-remote origin 'refs/tags/ready/*' 'refs/tags/hold/*' refs/heads/evidence 2>"$obs.err") \
    || { rq_err="unknown tag state$(first_err)"; return 1; }
  R_ATTEMPTED[i]=""; R_RECEIPTS[i]=""
  evidence=$(awk '$2=="refs/heads/evidence" {print $1}' <<<"${R_TAGS[i]}")
  if [[ -n $evidence && $evidence == "${R_EVSHA[i]:-}" ]]; then
    R_ATTEMPTED[i]=$(awk '{print $1, $2}' <<<"${R_RECEIPT_CACHE[i]}"); R_RECEIPTS[i]=${R_RECEIPT_CACHE[i]}
  elif [[ -n $evidence ]]; then
    timeout 60 git fetch --quiet --no-tags origin "$evidence" 2>"$obs.err" \
      || { rq_err="could not fetch the evidence branch$(first_err)"; return 1; }
    # Every attempted exact pin, and how its latest attempt stands, from the receipts:
    # "recipe pin state attempt", state being evidence (a bundle was published), failed:<exit>,
    # unpublished (ended 0 with no evidence receipt) or unended (no ended receipt yet).
    R_RECEIPTS[i]=$(python3 -I -c "$RECEIPT_STATES" "$evidence" 2>"$obs.err") \
      || { rq_err="unreadable receipts on the evidence branch$(first_err)"; return 1; }
    R_ATTEMPTED[i]=$(awk '{print $1, $2}' <<<"${R_RECEIPTS[i]}")
    R_EVSHA[i]=$evidence; R_RECEIPT_CACHE[i]=${R_RECEIPTS[i]}  # reused while the branch is unchanged
  fi
  R_QUEUE[i]=$queue
  R_ENTRIES[i]=$( { grep -v '^[[:space:]]*#' <<<"$queue" || true; } \
    | awk 'NF>=2 {a = "-"; for (k=3; k<=4 && k<=NF; k++) if ($k ~ /^args=./) a=substr($k,6); print $1, $2, a}')
}
# The first line of the last captured error, as ": <line>", for a reason reported once.
first_err() { local l; l=$(grep -m1 . "$obs.err" 2>/dev/null) && printf ': %s' "${l:0:200}"; }
# Reads receipts/<recipe>/<attempt>/{started,ended,evidence}.json at the evidence commit argv[1]
# (run in the checkout). A malformed started receipt fails the read, as before.
RECEIPT_STATES='import json, re, subprocess, sys
ev = sys.argv[1]
names = subprocess.run(["git", "ls-tree", "-r", "--name-only", ev, "--", "receipts"],
                       capture_output=True, text=True, check=True).stdout.split()
want = [n for n in names if re.fullmatch(r"receipts/[^/]+/[^/]+/(started|ended|evidence)\.json", n)]
out = subprocess.run(["git", "cat-file", "--batch"], input="".join(f"{ev}:{n}\n" for n in want).encode(),
                     capture_output=True, check=True).stdout
att = {}
pos = 0
for n in want:
    nl = out.index(b"\n", pos)
    head = out[pos:nl].split()
    if len(head) != 3 or head[1] != b"blob":
        raise ValueError("missing receipt " + n)
    size = int(head[2])
    body = out[nl + 1:nl + 1 + size].decode()
    pos = nl + 1 + size + 1
    a, kind = n.rsplit("/", 1)
    att.setdefault(a, {})[kind[:-5]] = body
pins = {}
for a in sorted(att):
    if "started" not in att[a]:
        continue
    r = json.loads(att[a]["started"])
    if r["event"] != "started" or not re.fullmatch(r"[0-9a-f]{40}", r["pin"]) or not re.fullmatch(r"[A-Za-z0-9_.-]+", r["recipe"]):
        raise ValueError("malformed started receipt")
    if "evidence" in att[a]:
        state = "evidence"
    elif "ended" in att[a]:
        try:
            rc = json.loads(att[a]["ended"]).get("exit")
        except ValueError:
            rc = None
        state = "unpublished" if rc == 0 else "failed:%s" % (rc if isinstance(rc, int) else "unknown")
    else:
        state = "unended"
    key = (r["recipe"], r["pin"])
    if pins.get(key, ("", ""))[0] != "evidence":  # any attempt with evidence settles the pin
        pins[key] = (state, a[len("receipts/"):])
for (recipe, pin), (state, a) in pins.items():
    print(recipe, pin, state, a)'
# The commit ready/<recipe> names, or nothing when it is unset or hold/<recipe> is set
# (run in the repository's checkout).
ready_of() {
  awk -v h="refs/tags/hold/$1" -v p="refs/tags/ready/$1^{}" -v r="refs/tags/ready/$1" \
      '$2==h {held=1} $2==p {pk=$1} $2==r {pl=$1}
       END {if (!held) print (pk ? pk : pl)}' <<<"${R_TAGS[$2]}"
}
# Repository i's entries whose ready tag is set, with no hold, at a commit not yet run on this
# machine (no marker in its ran/, which the waiter makes just before a run), and not already
# tried at that commit by this queue run. It runs in a subshell, so how every other entry
# stands goes to the file $obs as "recipe pin state [attempt]" lines, for note_states.
new_entries() {
  local i=$1 recipe branch args ready rec
  cd "${R_DIR[i]}" || return 0
  : > "$obs"
  while read -r recipe branch args; do
    [[ -z "$recipe" ]] && continue
    ready=$(ready_of "$recipe" "$i")
    if [[ -z "$ready" ]]; then
      if awk -v h="refs/tags/hold/$recipe" '$2==h {f=1} END {exit !f}' <<<"${R_TAGS[i]}"; then
        echo "$recipe - held" >> "$obs"
      else
        echo "$recipe - not-ready" >> "$obs"
      fi
      continue
    fi
    if [[ ! -f ${R_STATE[i]}/ran/$recipe-$ready/resumable ]]; then
      rec=$(awk -v r="$recipe" -v p="$ready" '$1==r && $2==p {print $3, $4; exit}' <<<"${R_RECEIPTS[i]}")
      if [[ -n $rec ]]; then echo "$recipe $ready $rec" >> "$obs"; continue; fi
      if [[ -e ${R_STATE[i]}/ran/$recipe-$ready ]]; then echo "$recipe $ready local" >> "$obs"; continue; fi
    fi
    if [[ -n "${tried[$i $recipe-$ready]:-}" ]]; then echo "$recipe $ready tried" >> "$obs"; continue; fi
    echo "$recipe $ready runnable" >> "$obs"
    echo "$recipe $branch $args $ready"
  done <<<"${R_ENTRIES[i]}"
}
# How each of repository i's entries stands (from $obs), reported once when first seen in a
# terminal state and again whenever it changes, never once per poll: the runner refreshes every
# minute under --wait. Attempted exact pins are never retried, whatever they report.
declare -A last_state=()
note_states() {
  local i=$1 recipe pin state attempt was msg
  declare -gA last_state
  R_COUNTS[i]=""
  while read -r recipe pin state attempt; do
    [[ -n $recipe ]] || continue
    R_COUNTS[i]+="${state%%:*}"$'\n'
    was=${last_state[$i $recipe]:-}
    last_state[$i $recipe]="$pin $state"
    [[ $was == "$pin $state" ]] && continue
    case $state in
      evidence) msg="completed: evidence published (receipts/$attempt); not rerun" ;;
      failed:*) msg="attempted remotely and failed (exit ${state#failed:}); inspect receipts/$attempt and its log; never retried" ;;
      unpublished) msg="attempted remotely, ended 0 with no evidence receipt; recover publication from receipts/$attempt; never retried" ;;
      unended) msg="attempted remotely with no ended receipt (running elsewhere or interrupted); inspect receipts/$attempt; never retried" ;;
      local) msg="attempted on this machine with no published receipt; preserve ran/$recipe-$pin for publication recovery; never retried" ;;
      held|not-ready|runnable) [[ -n $was ]] || continue; msg=$state ;;
      *) continue ;;
    esac
    [[ $pin == - ]] && say "$(label "$i")$recipe: $msg" || say "$(label "$i")$recipe@${pin:0:12} $msg"
  done < "$obs"
}
# One line for what the queue is doing while nothing is runnable: per repository, how many
# entries are settled with evidence, failed, missing evidence, unended, held or not ready.
idle_line() {
  local i out="" counts
  for i in "${!R_DIR[@]}"; do
    if [[ -n ${R_ERR[i]:-} ]]; then out+="; $(label "$i")unreadable (${R_ERR[i]})"; continue; fi
    counts=$(sort <<<"${R_COUNTS[i]:-}" | uniq -c | awk 'NF == 2 {
      n[$2] = $1 } END {
      split("evidence:completed,failed:failed,unpublished:missing evidence,unended:unended,local:local unpublished,tried:refused this run,held:held,not-ready:not ready", k, ",")
      for (j = 1; j in k; j++) { split(k[j], kv, ":"); if (n[kv[1]]) printf "%s%d %s", (s++ ? ", " : ""), n[kv[1]], kv[2] } }')
    out+="; $(label "$i")${counts:-no entries}"
  done
  echo "${out#; }"
}
# Report a repository's unreadable origin once per distinct reason, and its recovery.
note_read() {
  local i=$1 ok=$2
  if ((ok)); then
    [[ -n ${R_ERR[i]:-} ]] && say "$(label "$i")readable again (after: ${R_ERR[i]}, ${R_ERRN[i]} poll(s))"
    R_ERR[i]=""; R_ERRN[i]=0
  else
    R_ERRN[i]=$(( ${R_ERRN[i]:-0} + 1 ))
    [[ ${R_ERR[i]:-} == "$rq_err" ]] || say "$(label "$i")$rq_err; left out until it can be read (reported again only if the reason changes)"
    R_ERR[i]=$rq_err
  fi
}
# Run one "recipe branch args [ready]" line of repository i through its waiter; 0 if it ran.
run_one() {
  local i=$1 recipe branch args ready rc what with=()
  read -r recipe branch args ready <<<"$2"
  [[ -n $args && $args != - ]] && with=(--args "$args")
  # the lane the entry's row declares (a lane=<lane> column among its leading key=value fields)
  local lane
  lane=$(awk -v r="$recipe" '!/^[[:space:]]*#/ && $1 == r {
      for (k = 3; k <= NF && $k ~ /^[a-z]+=/; k++) if ($k ~ /^lane=/) { print substr($k, 6); exit } }' \
    <<<"${R_QUEUE[i]:-}" | head -1)
  [[ $lane =~ ^[a-z]+$ ]] || lane=""
  [[ -z "$recipe" ]] && return 1
  cd "${R_DIR[i]}" || { summary+=("$(label "$i")$recipe: refused: could not enter ${R_DIR[i]}"); return 1; }
  [[ -z "$ready" ]] && ready=$(ready_of "$recipe" "$i")
  [[ -n "$ready" ]] && tried[$i $recipe-$ready]=1
  local entry="$recipe $branch $args $ready" was_pending=0 had_pending=0
  [[ -n ${pending[$i]:-} ]] && had_pending=1
  grep -Fxq "$entry" <<<"${pending[$i]:-}" && was_pending=1
  say "== $(label "$i")$recipe ($branch)${lane:+ [$lane lane]}"
  if [[ $housing != native ]] && ! git -C "${R_DIR[i]}" cat-file -e "origin/${R_BRANCH[i]}:bench/podman/housing.py" 2>/dev/null; then
    say "$(label "$i")REFUSED: housing '$housing' is selected but ${R_NAME[i]}'s ${R_BRANCH[i]} has no bench/podman/housing.py; not run natively"
    summary+=("$(label "$i")$recipe: refused: housing unsupported")
    return 1
  fi
  # stdin from /dev/null, so that nothing the run starts can read this loop's entries
  local rq_status_before rq_status_after rq_dirty=0
  rq_status_before=$(git -C "${R_DIR[i]}" status --porcelain)
  # The waiting probe for the batch runner (this runner's own copy, the same repositories).
  WORKSTATION_WAITING_PROBE="bash $0 --waiting-probe" \
    WORKSTATION_QUEUE_REPOS=$(printf '%s\n' "${R_DIR[@]}") \
    WORKSTATION_QUEUE_CURRENT="${R_DIR[i]} $recipe $ready" \
    WORKSTATION_QUEUE_ARGS=$args WORKSTATION_EXPECTED_PIN=$ready AWAIT_SUBMIT_COPY=1 bash "${R_WAITER[i]}" "$recipe" "$branch" --no-suspend --hours 0 "${with[@]}" </dev/null
  rc=$?
  rq_status_after=$(git -C "${R_DIR[i]}" status --porcelain)
  if [[ -z $lane && "$rq_status_after" != "$rq_status_before" ]]; then
    rq_dirty=1
    R_DIRTY[i]=1
    say "$(label "$i")DIRTY: recipe $recipe changed git status in ${R_DIR[i]}; refusing further runs in this checkout"
    diff -u <(printf '%s\n' "$rq_status_before") <(printf '%s\n' "$rq_status_after") | sed 's/^/  /' || true
    git -C "${R_DIR[i]}" status --short | sed 's/^/  /'
    (( rc == 0 || rc == 75 )) && rc=1
  fi
  # Admission versus advancement: a fresh experiment admitted while others were pending
  # spends the allowance whether it completes or yields; advancing a pending experiment
  # (oldest first, then to the back) restores one fresh admission. A refusal measured
  # nothing and changes neither.
  if ((rc == 0 || rc == 1 || rc == 75)); then
    pending[$i]=$(grep -Fxv "$entry" <<<"${pending[$i]:-}" || true)
    if ((rq_dirty == 0 && rc == 75)) && [[ -f ${R_STATE[i]}/ran/$recipe-$ready/resumable ]]; then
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
  ((rq_dirty)) && what="ran: failed (checkout left dirty)"
  summary+=("$(label "$i")$recipe${lane:+ [$lane]}: $what")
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
    if ! read_queue "$i"; then note_read "$i" 0; continue; fi
    note_read "$i" 1
    R_TODO[i]=$(new_entries "$i")
    note_states "$i"
    suspend_stale "$i"
    reconstruct_pending "$i"
    if [[ -n ${R_TODO[i]} ]]; then
      any=0; say "$1 $(label "$i")new on origin:"; indent <<<"${R_TODO[i]}"
    fi
  done
  return $any
}

# The waiting probe's answer (see the header): read every repository afresh, as at a boundary.
if ((probe)); then
  read -r cur_dir cur_recipe cur_pin <<<"${WORKSTATION_QUEUE_CURRENT:-}"
  unknown=0; out=""; others=0
  ((${#R_DIR[@]} == ${#repos[@]})) || unknown=1  # a repository left out cannot be read
  for i in "${!R_DIR[@]}"; do
    if ! read_queue "$i"; then say "$(label "$i")$rq_err"; unknown=1; continue; fi
    while read -r recipe branch args ready; do
      [[ -n $recipe ]] || continue
      [[ ${R_DIR[i]} == "$cur_dir" && $recipe == "$cur_recipe" && $ready == "$cur_pin" ]] && continue
      if [[ ${R_DIR[i]} == "$cur_dir" ]]; then
        out+="${R_NAME[i]} $recipe $ready"$'\n'
      else
        others=$((others + 1))
      fi
    done < <(new_entries "$i")
  done
  # The answer is published in the asking repository's evidence: another repository's entries
  # are counted, never named.
  ((others)) && out+="$others entr$( ((others == 1)) && echo y || echo ies) in another served repository"$'\n'
  rm -f "${R_WAITER[@]}" "$obs" "$obs.err"
  if [[ -n $out ]]; then printf '%s' "$out" >&3; exit 0; fi
  ((unknown)) && exit 2
  exit 1
fi

# The first pass: every entry of every repository's queue, through its waiter.
for i in "${!R_DIR[@]}"; do
  if ! read_queue "$i"; then
    say "$(label "$i")$rq_err"
    ((multi)) || exit 5
    R_ERR[i]=$rq_err; R_ERRN[i]=1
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
  note_states "$i"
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
  last_idle=$(idle_line); last_idle_at=$(date +%s)
  say "idle, nothing runnable: $last_idle"
  say "waiting up to $wait h for new work (checking origin every $(( poll / 60 )) min)"
  while (( $(date +%s) < deadline )); do
    remaining=$((deadline - $(date +%s)))
    delay=$poll; ((delay > remaining)) && delay=$remaining
    sleep "$delay"
    if ! gather_new ""; then
      # nothing runnable: say so when the picture changes, else once every heartbeat
      line=$(idle_line)
      if [[ $line != "$last_idle" ]] || (( $(date +%s) - last_idle_at >= heartbeat )); then
        say "idle, nothing runnable: $line"
        last_idle=$line; last_idle_at=$(date +%s)
      fi
      continue
    fi
    last_idle=""
    run_pass
    deadline=$(( $(date +%s) + wait_secs ))
    say "waiting up to $wait h more for new work"
  done
  say "nothing new for $wait h: done waiting"
fi

for i in "${!R_DIR[@]}"; do
  if (( ! ${R_DIRTY[i]:-0} )); then
    b=${R_BRANCH[i]}
    git -C "${R_DIR[i]}" checkout --quiet "$b" 2>/dev/null \
      && git -C "${R_DIR[i]}" merge --quiet --ff-only "origin/$b" 2>/dev/null
  fi
  rm -f "${R_WAITER[i]}"
done
rm -f "$obs" "$obs.err"
say "summary:"; for s in "${summary[@]}"; do say "  $s"; done
if ((suspend)); then
  say "suspending in 30 s (Ctrl-C to cancel)"; sleep 30
  systemctl suspend || say "systemctl suspend failed"
fi
exit $worst
