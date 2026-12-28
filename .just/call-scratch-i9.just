# The memory a decode_parallel call supplies to itself (research/composition-probes/call-scratch-acquisition,
# i9/README.md): the plan, the source frozen from its candidate, the descriptors, both compiled arms through
# ab's own validation, one real small-file round, and the frozen scorer on synthetic rows. No timing is judged.
validate-bench-call-scratch-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    plan=bench/cooperative/bench-call-scratch-i9.json
    dir=research/composition-probes/call-scratch-acquisition/i9
    candidate=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["candidate"])' "$plan")
    base=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["baseline"])' "$plan")
    for c in "$candidate" "$base"; do
      git cat-file -e "$c^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$c"
    done
    grep -qx "BASE=$base" "$dir/child.sh" || { echo "child.sh builds another baseline"; exit 1; }
    git diff --quiet "$candidate" HEAD -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs \
      || { echo "validate-bench-call-scratch-i9: the source differs from $candidate"; exit 1; }
    python3 -B - "$plan" <<'PY'
    import hashlib, json, sys
    sys.path.insert(0, "bench")
    import cooperative, coop_measure
    plan = json.load(open(sys.argv[1]))
    cooperative.validate(plan)
    problems = coop_measure.validate_measure(plan)
    assert not problems, problems
    for path, want in plan["measure"]["files"].items():
        if path != "corpora/wikidata.bz2":
            assert hashlib.sha256(open(path, "rb").read()).hexdigest() == want, path
    coop_measure.prepare_batch(plan)
    PY
    m() { python3 -c 'import json,sys; m=json.load(open(sys.argv[1]))["measure"]; print(eval(sys.argv[2]))' "$plan" "$1"; }
    target/release/examples/ab validate run target/call-scratch-validation.jsonl \
      --arms "$(m '",".join(m["arms"])')" --threads 10 --rounds 24 --round-start 0 \
      $(m '" ".join(m["args"])') $(m '" ".join(m["files"])')
    t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
    python3 -B - "$t" <<'PY'
    import json, sys
    def rows(small, x4, text):
        for r in range(24):
            for c, ratio in (("small-0", small), ("small-3", small), ("small-6", small), ("small-9", small),
                             ("wikidata", 1), ("wikidata-x4", x4), ("text", text), ("random", 1), ("records", 1)):
                for arm, k in (("cand-whole", ratio), ("stock-whole", 1)):
                    yield {"round": r, "corpus": c, "threads": 10, "arm": arm + "@x", "hash": c, "rss_kb": 100,
                           "api_s": k * (1 + 0.004 * ((r * 5 + len(arm)) % 3)), "termination": "success"}
    for name, a in (("ACCEPT", (0.95, 1, 1)), ("NO GAIN", (1, 1, 1)), ("GUARD", (0.95, 1.02, 1)), ("GUARD2", (0.95, 1, 1.03))):
        open(f"{sys.argv[1]}/{name}", "w").write("".join(json.dumps(r) + "\n" for r in rows(*a)))
    PY
    for want in "ACCEPT" "NO GAIN" "GUARD" "GUARD2"; do
      python3 -B "$dir/score.py" "$t/$want" | tail -1 | grep -qx "${want%2}" || { echo "scorer: $want"; exit 1; }
    done
    echo "validate-bench-call-scratch-i9: plan, frozen source, descriptors, arms and scorer valid"
