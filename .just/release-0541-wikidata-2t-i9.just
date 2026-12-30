# The one re-run of the cell that failed 0.5.41's release preflight, Wikidata at two threads
# (research/composition-probes/release-0541-wikidata-2t/README.md): plan, source, arms and scorer. No timing.
validate-bench-release-0541-wikidata-2t-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    plan=bench/cooperative/bench-release-0541-wikidata-2t-i9.json
    dir=research/composition-probes/release-0541-wikidata-2t
    candidate=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["candidate"])' "$plan")
    base=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["baseline"])' "$plan")
    for c in "$candidate" "$base"; do
      git cat-file -e "$c^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$c"
    done
    git diff --quiet "$candidate" HEAD -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs \
      || { echo "validate-bench-release-0541-wikidata-2t-i9: the source differs from $candidate"; exit 1; }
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
    target/release/examples/ab validate run target/release-0541-wikidata-2t-validation.jsonl \
      --arms "$(m '",".join(m["arms"])')" --threads "$(m '",".join(map(str, m["threads"]))')" \
      --rounds 640 --round-start 0 $(m '" ".join(m["args"])') $(m '" ".join(m["files"])')
    python3 -B "$dir/test_score.py"
    echo "validate-bench-release-0541-wikidata-2t-i9: plan, source, arms and scorer valid"
