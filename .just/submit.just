# Workstation evidence, submitted (RULES C5): `just submit <recipe> [args]` runs the recipe
# exactly as `just <recipe>` would, then archives the bundle it made on the `evidence` branch.
# Where the queue file declares "# receipts: evidence", the run also publishes its started,
# evidence and ended receipts there (bench/receipt.sh; the waiter publishes them for queued
# runs, and a manual run on a clean checkout publishes its own). Nothing is posted to an issue.
# Opt-in: the bare `just <recipe>` submits nothing. A failed submission keeps the bundle: `just submit-bundle <tarball>` retries it
# without running anything again.
# One run at a time on the machine: `just submit` holds the flock on
# ${XDG_STATE_HOME:-~/.local/state}/workstation/queue.lock while the recipe runs (or keeps the
# one the workstation queue passed down), and refuses to start while anything else holds it.

# run a workstation recipe, then submit the bundle it made as evidence
submit recipe *args:
    #!/usr/bin/env bash
    set -uo pipefail
    # Under the Podman housing (bench/podman/README.md) experiments run only in its container,
    # through the queue or `just submit-when-ready`; a native run needs the owner's explicit
    # WORKSTATION_HOUSING=native for that invocation.
    housing_conf=${XDG_CONFIG_HOME:-}; [[ $housing_conf == /* ]] || housing_conf=$HOME/.config
    housing=${WORKSTATION_HOUSING:-$(sed -n 's/^[[:space:]]*backend[[:space:]]*=[[:space:]]*\([A-Za-z]*\).*/\1/p' "$housing_conf/workstation/housing" 2>/dev/null | tail -1)}
    if [[ ${housing:-native} != native ]]; then
      echo "submit: the workstation housing selects '$housing', so {{ recipe }} is not run natively (nothing was run)."
      echo "submit: queue it (just workstation-queue / just submit-when-ready), or run natively by choice with WORKSTATION_HOUSING=native just submit {{ recipe }}"
      exit 1
    fi
    if ! { [[ ${WORKSTATION_LOCK_FD:-} =~ ^[0-9]+$ ]] && flock -n "$WORKSTATION_LOCK_FD" 2>/dev/null; }; then
      lock=${XDG_STATE_HOME:-}; [[ $lock == /* ]] || lock=$HOME/.local/state
      lock=$lock/workstation/queue.lock
      mkdir -p "${lock%/*}" && exec 9>>"$lock" || { echo "submit: could not open the machine lock $lock (nothing was run)"; exit 1; }
      flock -n 9 || { echo "submit: another workstation run holds the machine lock $lock ($(cat "$lock" 2>/dev/null)); nothing was run"; exit 1; }
      echo "pid $$, just submit {{ recipe }}, since $(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$lock"
    fi
    # a manual run's own receipts (a queued run's waiter has already started its attempt)
    own_attempt=""
    # (AWAIT_SUBMIT_NOTICES=0 or a waiter whose own start receipt failed turns this off)
    if [[ -z ${WORKSTATION_ATTEMPT:-} && ${AWAIT_SUBMIT_NOTICES:-1} == 1 && -z ${WORKSTATION_NO_RECEIPTS:-} && -f bench/receipt.sh ]] \
       && [[ $(bash bench/receipt.sh meta receipts) == evidence ]]; then
      if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
        echo "submit: the checkout has uncommitted changes, so this run has no exact pin: no receipts"
      elif out=$(timeout 120 bash bench/receipt.sh start {{ recipe }} "$(git rev-parse HEAD)" "$(git rev-parse --abbrev-ref HEAD)" "" {{ args }}); then
        read -r WORKSTATION_ATTEMPT started_at <<<"$(tail -1 <<<"$out")"
        export WORKSTATION_ATTEMPT; own_attempt=1
        echo "submit: receipts/$WORKSTATION_ATTEMPT/started.json"
      else
        echo "submit: the started receipt was not published (the run goes on)"
      fi
    fi
    end_receipt() { [ -z "$own_attempt" ] || timeout 120 bash bench/receipt.sh end "$WORKSTATION_ATTEMPT" {{ recipe }} "$(git rev-parse HEAD)" "$1" "$started_at" "" || echo "submit: the ended receipt was not published"; }
    # the bundle is the one bench/bundle.sh says it made (it appends its path to SUBMIT_BUNDLES);
    # only a recipe that never ran bundle.sh falls back to the new target/*/*.tar.gz, so a tarball
    # a recipe fetches or caches under target/ is never taken for its bundle
    export SUBMIT_BUNDLES
    SUBMIT_BUNDLES=$(mktemp) || { echo "submit: could not make a temporary file (nothing was run)"; exit 1; }
    before=$(ls target/*/*.tar.gz 2>/dev/null | sort)
    {{ just_executable() }} {{ recipe }} {{ args }}
    status=$?
    made=$(sort -u "$SUBMIT_BUNDLES" | grep . || true)
    rm -f "$SUBMIT_BUNDLES"
    if [ -z "$made" ]; then
      made=$(comm -13 <(echo "$before") <(ls target/*/*.tar.gz 2>/dev/null | sort) | grep . || true)
    fi
    [ "$(echo "$made" | grep -c .)" = 1 ] || { echo "submit: {{ recipe }} made $(echo "$made" | grep -c .) bundles, not one$([ -z "$made" ] || echo " ($(echo $made))"); submit one with: just submit-bundle <tarball>"; end_receipt "$(( status ? status : 1 ))"; exit 1; }
    bash bench/submit.sh "$made" || { echo "submit: not fully submitted (the bundle is kept; it may already be archived). Retry with: ${WORKSTATION_ATTEMPT:+WORKSTATION_ATTEMPT=$WORKSTATION_ATTEMPT }just submit-bundle $made"; end_receipt "$(( status ? status : 1 ))"; exit 1; }
    end_receipt "$status"
    exit $status

# submit a bundle already made (a retry: nothing is run again)
submit-bundle tarball:
    bash bench/submit.sh {{ tarball }}

# wait for the recipe's ready tag on origin, then run `just submit <recipe>` once (under the machine lock) and suspend
submit-when-ready recipe branch *args:
    bash bench/await-submit.sh {{ recipe }} {{ branch }} {{ args }}

# run every ready queue entry once, then suspend: this checkout's, or every --repo PATH / ~/.config/workstation/repos queue in turns, under one machine lock
workstation-queue *args:
    bash bench/run-queue.sh {{ args }}

# list the checkouts the workstation queue serves (~/.config/workstation/repos), adding any given
workstation-repos *paths:
    #!/usr/bin/env bash
    set -euo pipefail
    c=${XDG_CONFIG_HOME:-}; [[ $c == /* ]] || c=$HOME/.config
    f=$c/workstation/repos
    for p in {{ paths }}; do
      d=$(git -C "$p" rev-parse --show-toplevel 2>/dev/null) || { echo "workstation-repos: $p is not a git checkout"; exit 1; }
      mkdir -p "${f%/*}"; touch "$f"
      if grep -qxF "$d" "$f"; then echo "already listed: $d"; else echo "$d" >> "$f"; echo "added: $d"; fi
    done
    if [[ -f $f ]]; then echo "$f:"; sed 's/^/  /' "$f"; else echo "no $f: just workstation-queue serves the checkout it is run from"; fi

# build the Podman housing's image (bench/podman/README.md): run by the owner, with network, outside any experiment
housing-image:
    podman build --pull=newer -t "$(python3 -I bench/podman/housing.py image)" -f bench/podman/Containerfile bench/podman

# the Podman housing's real containment acceptance (bench/podman/ACCEPTANCE.md, part C), on this host
housing-acceptance:
    MIBZ2_PODMAN_ACCEPTANCE=1 python3 bench/test_podman_containment.py -v
