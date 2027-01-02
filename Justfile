import ".just/bench.just"
import ".just/general-dispatch-i9.just"
import ".just/general-dispatch-x4-i9.just"
import ".just/service-guarded.just"
import ".just/service-tg.just"
import ".just/cold-start.just"
import ".just/commit.just"
import ".just/competitors.just"
import ".just/docs.just"
import ".just/submit.just"
import ".just/python.just"
import ".just/quality.just"
import ".just/rust.just"
import ".just/contiguous-large-output.just"
import ".just/scanner-input-window-i9.just"
import ".just/scanner-input-window-text-i9.just"
import ".just/scanner-window-composition-i9.just"
import ".just/inmem-lifecycle-consolidation-i9.just"
import ".just/one-worker-i9.just"
import ".just/strip-constructor-lb64-i9.just"
import ".just/p-fused-z-0540-i9.just"
import ".just/v0541-c4-i9.just"
import ".just/inmem-low-threads-i9.just"
import ".just/inmem-high-concurrency-i9.just"
import ".just/sparse-open-long-i9.just"
import ".just/sparse-open-stream-i9.just"
import ".just/wide-symbol-front-i9.just"
import ".just/release-preflight.just"
import ".just/release-0538-text-8t-i9.just"
import ".just/release-0541-wikidata-2t-i9.just"
import ".just/ship.just"
import ".just/share-nothing.just"
import ".just/text-knee.just"
import ".just/stream-split.just"
import ".just/text-walk-l3.just"
import ".just/text-walk-snoop.just"
import ".just/clock-modes.just"
import ".just/contended-first-touch-i9.just"
import ".just/long-visit-pmu-i9.just"
import ".just/settle-zero.just"
import ".just/forward-adopt.just"
import ".just/scanner-contention.just"
import ".just/block-size-route.just"
import ".just/forward-adopt-rescue.just"
import ".just/pinned-trim-cliffs.just"
import ".just/composition-transfer.just"
import ".just/packed-word-transfer.just"

import ".just/segmented-u24-transfer.just"
import ".just/wavefront-column.just"
import ".just/distillate-i9.just"
import ".just/stage-counters-i9.just"
import ".just/elimination-chain-i9.just"
import ".just/v6-in-context-i9.just"
import ".just/par-fused-i9.just"
import ".just/split-flatq-i9.just"
import ".just/worker-kernel-stack-i9.just"
import ".just/par-fused-lowt-i9.just"
import ".just/retained-rank-breadth.just"
import ".just/retained-rank-stack-i9.just"
import ".just/representation-constructors-i9.just"
import ".just/atlas-stack-i9.just"
import ".just/front-ranks-adopt-i9.just"
import ".just/settled-front-ranks-adopt-i9.just"
import ".just/front-ranks-i9.just"
import ".just/factorial-stack-i9.just"
import ".just/factorial-v5-i9.just"
import ".just/factorial-sstar-confirm-i9.just"
import ".just/factorial-sstar-guardrail-followup-i9.just"
import ".just/one-construction-i9.just"
import ".just/low-thread-worker-only-i9.just"
import ".just/ten-worker-memory-traffic-i9.just"
import ".just/recalibrate-model-i9.just"
import ".just/critical-path-i9.just"
import ".just/service-cost-i9.just"
import ".just/wait-reasons-i9.just"
import ".just/busy-neighbours-i9.just"
import ".just/cache-or-traffic-i9.just"

default: clippy

ci_opt := if env("PRE_COMMIT_HOME", "") != "" { "-ci" } else { "" }

precommit:
    just pc{{ci_opt}}

pc:     fmt code-quality lint
pc-fix: fmt code-quality-fix
pc-ci:      code-quality

prepush: check clippy docs py

# (Not running ty in lint recipe)
lint: ruff-check # lint-action

fmt:     ruff-fmt code-quality-fix

full:    pc prepush build test py
full-ci: pc-ci prepush         py

# usage:
#   just e                -> open Justfile normally
#   just e foo            -> search for "foo" and open Justfile at that line
#   just e @bar           -> search for "^bar" (recipe name) and open Justfile at that line
#
e target="":
    #!/usr/bin/env -S echo-comment --color bold-red
    if [[ "{{target}}" == "" ]]; then
      $EDITOR Justfile
    else
      pat="{{target}}"
      if [[ "$pat" == @* ]]; then
        pat="^${pat:1}"   # strip @ and prefix with ^
      fi
      line=$(rg -n "$pat" Justfile .just/*.just | head -n1 | cut -d: -f1,2)
      if [[ -n "$line" ]]; then
        $EDITOR +${line#*:} ${line%%:*}
      else
        # No match for: $pat
        exit 1
      fi
    fi

lint-action:
    actionlint .github/workflows/*.yml

# The frontier (frontier/README.md): what to read and what to take
frontier-brief *args:
    python3 frontier/tools/frontier.py brief {{args}}

frontier-status:
    python3 frontier/tools/frontier.py status && python3 frontier/tools/frontier.py check

# Same frozen invocation as research/composition-probes/forward-slot4-i9-transfer/recipe.just.
# Keep this entry inline for existing fixtures that copy Justfile and .just without research/.
bench-forward-slot4-transfer *args:
    bash research/composition-probes/forward-slot4-i9-transfer/run.sh {{args}}

# The fully paid pool's memory levers, incremental discovery and a 2W window, against PSHL
# (decoder-composition--pshl-memory-relief; frozen in research/composition-probes/pshl-memory-relief/README.md)
bench-pshl-memory-relief *args:
    bash research/composition-probes/pshl-memory-relief/physical.sh {{args}}
