# The scanner's in-place input window (research/composition-probes/scanner-input-window, i9
# registration): the plan's schema and measure, the source unchanged from the registered
# candidate, the runner and scorer unchanged from their registered digests, both arms through
# ab's own validation (child.sh builds the base's ab, as the run does) and the frozen scorer on
# synthetic rows. No timing.
validate-bench-scanner-input-window-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    plan=bench/cooperative/bench-scanner-input-window-i9.json
    dir=research/composition-probes/scanner-input-window
    candidate=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["candidate"])' "$plan")
    base=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["baseline"])' "$plan")
    for c in "$candidate" "$base"; do
      git cat-file -e "$c^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$c"
    done
    git diff --quiet "$candidate" HEAD -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs \
      || { echo "validate-bench-scanner-input-window-i9: the source differs from $candidate"; exit 1; }
    grep -qx "BASE=$base" "$dir/child.sh"
    (cd "$dir" && sha256sum --check --quiet registered.sha256)
    python3 -B - "$plan" <<'PY'
    import json, sys
    sys.path.insert(0, "bench")
    import cooperative, coop_measure
    plan = json.load(open(sys.argv[1]))
    cooperative.validate(plan)
    problems = coop_measure.validate_measure(plan)
    assert not problems, problems
    coop_measure.prepare_batch(plan)
    PY
    m() { python3 -c 'import json,sys; m=json.load(open(sys.argv[1]))["measure"]; print(eval(sys.argv[2]))' "$plan" "$1"; }
    target/release/examples/ab validate run target/scanner-input-window-validation.jsonl \
      --arms "$(m '",".join(m["arms"])')" --threads "$(m '",".join(map(str, m["threads"]))')" \
      --rounds 16 --round-start 0 $(m '" ".join(m["args"])') $(m '" ".join(m["files"])')
    python3 -B "$dir/test_score.py"
    echo "validate-bench-scanner-input-window-i9: plan, source, arms and scorer valid"
