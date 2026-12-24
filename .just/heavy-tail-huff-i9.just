# The heavy-tailed Huffman root comparison (research/composition-probes/heavy-tail-huff-tables, i9
# registration): the plan's schema and measure, the source and frozen paths unchanged from the
# registered candidate, both arms through ab's own validation (child.sh builds the base's ab and
# makes the executables' inputs, as the run does) and the frozen scorer on synthetic rows. No
# timing; the Wikidata and text corpora exist only on the workstation.
validate-bench-heavy-tail-huff-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    plan=bench/cooperative/bench-heavy-tail-huff-i9.json
    dir=research/composition-probes/heavy-tail-huff-tables
    candidate=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["candidate"])' "$plan")
    base=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"]["baseline"])' "$plan")
    for c in "$candidate" "$base"; do
      git cat-file -e "$c^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$c"
    done
    git diff --quiet "$candidate" HEAD -- src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs \
      "$dir/child.sh" "$dir/score.py" "$dir/cargo-x3.tool" "$dir/clippy-driver-x6.tool" \
      || { echo "validate-bench-heavy-tail-huff-i9: frozen paths differ from $candidate"; exit 1; }
    grep -qx "BASE=$base" "$dir/child.sh"
    python3 -B - "$plan" <<'PY'
    import hashlib, json, sys
    sys.path.insert(0, "bench")
    import cooperative, coop_measure
    plan = json.load(open(sys.argv[1]))
    cooperative.validate(plan)
    problems = coop_measure.validate_measure(plan)
    assert not problems, problems
    for path, want in plan["measure"]["files"].items():
        if path.endswith(".tool"):
            got = hashlib.sha256(open(path, "rb").read()).hexdigest()
            assert got == want, f"{path}: {got} != {want}"
    coop_measure.prepare_batch(plan)
    PY
    m() { python3 -c 'import json,sys; m=json.load(open(sys.argv[1]))["measure"]; print(eval(sys.argv[2]))' "$plan" "$1"; }
    cargo build --release --locked --example ab
    target/release/examples/ab validate run target/heavy-tail-huff-validation.jsonl \
      --arms "$(m '",".join(m["arms"])')" --threads "$(m '",".join(map(str, m["threads"]))')" \
      --rounds 16 --round-start 0 $(m '" ".join(m["args"])') $(m '" ".join(m["files"])')
    t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
    python3 -B - "$t" <<'PY'
    import json, sys
    def rows(cells):
        for rnd in range(16):
            for corpus in ("cargo-x3", "clippy-driver-x6", "wikidata", "text"):
                for t in (1, 10):
                    for arm in ("wide", "narrow"):
                        r = cells.get((corpus, t), 1.0) if arm == "wide" else 1.0
                        yield {"round": rnd, "corpus": corpus, "threads": t, "arm": f"{arm}@x",
                               "wall": r * (1 + 0.004 * ((rnd * 7 + t + len(arm)) % 3)),
                               "hash": corpus, "termination": "success"}
    cases = {"pass": {("cargo-x3", 10): 0.95},
             "level": {},
             "one-thread": {("cargo-x3", 1): 0.95},
             "wikidata": {("cargo-x3", 10): 0.95, ("wikidata", 10): 1.03},
             "executable": {("cargo-x3", 10): 0.95, ("clippy-driver-x6", 1): 1.03}}
    for name, cells in cases.items():
        with open(f"{sys.argv[1]}/{name}.jsonl", "w") as f:
            f.writelines(json.dumps(r) + "\n" for r in rows(cells))
    PY
    python3 -B "$dir/score.py" "$t/pass.jsonl" | tail -1 | grep -qx PASS
    for c in level one-thread wikidata executable; do
      python3 -B "$dir/score.py" "$t/$c.jsonl" | tail -1 | grep -qx FAIL
    done
    echo "validate-bench-heavy-tail-huff-i9: plan, frozen paths, inputs, arms and scorer valid"
