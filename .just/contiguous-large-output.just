# The contiguous large-output comparison (#3628; research/composition-probes/contiguous-large-output,
# i9 registration): the plan's schema and measure, the source the i9 ran and the frozen
# paths unchanged from its registered candidate, the tracked descriptors' digests, both compiled arms through ab's own validation
# (child.sh builds master's ab, de62367f / v0.5.35, as the run does) and the frozen scorer on synthetic rows.
# No timing; the corpora themselves exist only on the workstation.
validate-bench-contiguous-large-output-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    plan=bench/cooperative/bench-contiguous-large-output-i9.json
    dir=research/composition-probes/contiguous-large-output
    python3 -B -c 'import json, sys; sys.path.insert(0, "bench"); import cooperative; cooperative.validate(json.load(open(sys.argv[1])))' "$plan"
    candidate=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["candidate"])' "$plan")
    base=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["baseline"])' "$plan")
    for c in "$candidate" "$base"; do
      git cat-file -e "$c^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$c"
    done
    # The registered run is complete: its source is frozen at the commit the i9 ran, not at HEAD,
    # which has since merged master. A new run needs a new candidate, registered in the plan.
    ran=37026838bafbb0fde2beec2aa189aace961ba73f
    git cat-file -e "$ran^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$ran"
    git diff --quiet "$candidate" "$ran" -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs \
      || { echo "validate-bench-contiguous-large-output-i9: the source run at $ran differs from $candidate"; exit 1; }
    git diff --quiet "$candidate" HEAD -- "$dir/child.sh" "$dir/score.py" "$dir/wikidata-x4.concat" "$dir/wikidata-x8.concat" \
      || { echo "validate-bench-contiguous-large-output-i9: frozen paths differ from $candidate"; exit 1; }
    python3 -B - "$plan" <<'PY'
    import hashlib, json, sys
    sys.path.insert(0, "bench")
    import cooperative, coop_measure
    plan = json.load(open(sys.argv[1]))
    cooperative.validate(plan)
    problems = coop_measure.validate_measure(plan)
    assert not problems, problems
    for path, want in plan["measure"]["files"].items():
        if path.endswith(".concat"):
            got = hashlib.sha256(open(path, "rb").read()).hexdigest()
            assert got == want, f"{path}: {got} != {want}"
            assert open(path).read().split() == ["corpora/wikidata.bz2"] * int(path[-8]), path
    coop_measure.prepare_batch(plan)
    PY
    m() { python3 -c 'import json,sys; m=json.load(open(sys.argv[1]))["measure"]; print(eval(sys.argv[2]))' "$plan" "$1"; }
    cargo build --release --locked --example ab
    target/release/examples/ab validate run target/contiguous-large-output-validation.jsonl       --arms "$(m '",".join(m["arms"])')" --threads "$(m '",".join(map(str, m["threads"]))')"       --rounds 12 --round-start 0 $(m '" ".join(m["args"])') $(m '" ".join(m["files"])')
    t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
    python3 -B - "$t" <<'PY'
    import json, sys
    rows = []
    for rnd in range(12):
        for corpus, fixed, master in (("wikidata-x8", 0.8, 1.6), ("wikidata-x4", 0.4, 0.4),
                                      ("text", 0.02, 0.02), ("pattern", 0.01, 0.01), ("runs", 0.01, 0.01)):
            for t in (10, 20):
                for arm, wall in (("fixed-whole", fixed), ("master-whole", master)):
                    rows.append({"round": rnd, "corpus": corpus, "threads": t, "arm": f"{arm}@x",
                                 "wall": wall * (1 + 0.01 * ((rnd * 7 + t) % 3)), "hash": corpus,
                                 "termination": "success"})
    open(f"{sys.argv[1]}/pass.jsonl", "w").write("".join(json.dumps(r) + "\n" for r in rows))
    for r in rows:
        if r["corpus"] == "wikidata-x8" and r["arm"].startswith("fixed"):
            r["wall"] = 1.7
    open(f"{sys.argv[1]}/fail.jsonl", "w").write("".join(json.dumps(r) + "\n" for r in rows))
    for r in rows:
        if r["corpus"] == "wikidata-x8" and r["arm"].startswith("fixed"):
            r["wall"] = 0.8
        if r["corpus"] == "pattern" and r["arm"].startswith("fixed"):
            r["wall"] *= 1.08
    open(f"{sys.argv[1]}/guard.jsonl", "w").write("".join(json.dumps(r) + "\n" for r in rows))
    PY
    python3 -B "$dir/score.py" "$t/pass.jsonl" | tail -1 | grep -qx PASS
    python3 -B "$dir/score.py" "$t/fail.jsonl" | tail -1 | grep -qx FAIL
    python3 -B "$dir/score.py" "$t/guard.jsonl" | tail -1 | grep -qx FAIL
    echo "validate-bench-contiguous-large-output-i9: plan, frozen paths, descriptors, arms and scorer valid"
