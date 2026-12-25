# The i9 comparison that decides #3992 (research/composition-probes/wide-symbol-front-i9): the
# plan's schema and measure, the pin's decoder source and the frozen paths unchanged from the
# registered candidate, the candidate differing from its baseline only in #3992's files, the
# descriptors, both compiled arms through ab's own validation (child.sh builds the baseline's ab,
# as the run does), the three made inputs' digests, and the scorer's tests. No timing.
validate-bench-wide-symbol-front-i9:
    #!/usr/bin/env bash
    set -euo pipefail
    plan=bench/cooperative/bench-wide-symbol-front-i9.json
    dir=research/composition-probes/wide-symbol-front-i9
    say() { echo "validate-bench-wide-symbol-front-i9: $*"; }
    role() { python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["roles"][sys.argv[2]])' "$plan" "$1"; }
    candidate=$(role candidate)
    base=$(role baseline)
    # v0.5.35 is where inputs.py reads wide-source from
    for c in "$candidate" "$base" de62367f42d7912b58bc93cbffe32e556aa2a11a; do
      git cat-file -e "$c^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$c"
    done
    build=(src Cargo.toml Cargo.lock build.rs rust-toolchain.toml examples/ab.rs)
    git diff --quiet "$candidate" HEAD -- "${build[@]}" || { say "the decoder source differs from $candidate"; exit 1; }
    moved=$(git diff --name-only --no-renames "$candidate" HEAD -- "$dir")
    moved=$(grep -vxF -e "$dir/README.md" -e "$dir/plan.draft.json" <<<"$moved" | xargs || true)
    [[ -z "$moved" ]] || { say "frozen paths differ from $candidate: $moved"; exit 1; }
    [[ "$(git diff --name-only "$base" "$candidate" -- "${build[@]}" | xargs)" == \
      "src/placed/contiguous.rs src/rle.rs src/runs.rs src/runs/tests.rs" ]] \
      || { say "the arms differ in more than #3992's files"; exit 1; }
    python3 -B - "$plan" <<'PY'
    import hashlib, json, sys
    sys.path.insert(0, "bench")
    import cooperative, coop_measure
    plan = json.load(open(sys.argv[1]))
    cooperative.validate(plan)
    problems = coop_measure.validate_measure(plan)
    assert not problems, problems
    for path, want in plan["measure"]["files"].items():
        if path.endswith((".concat", ".made")):
            got = hashlib.sha256(open(path, "rb").read()).hexdigest()
            assert got == want, f"{path}: {got} != {want}"
    sys.path.insert(0, "research/composition-probes/wide-symbol-front-i9")
    import score
    stems = {p.rsplit("/", 1)[-1].rsplit(".", 1)[0] for p in plan["measure"]["files"]}
    assert stems == set(score.CORPORA) and tuple(plan["measure"]["threads"]) == score.THREADS
    assert plan["batches"] * plan["rounds_per_batch"] == score.ROUNDS
    PY
    m() { python3 -c 'import json,sys; m=json.load(open(sys.argv[1]))["measure"]; print(eval(sys.argv[2]))' "$plan" "$1"; }
    cargo build --release --locked --example ab
    target/release/examples/ab validate run target/wide-symbol-front-i9-validation.jsonl \
      --arms "$(m '",".join(m["arms"])')" --threads "$(m '",".join(map(str, m["threads"]))')" \
      --rounds 4 --round-start 0 $(m '" ".join(m["args"])') $(m '" ".join(m["files"])')
    t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
    for n in exe lib source; do python3 -I "$dir/inputs.py" "$(cat "$dir/wide-$n.made")" "$t/$n.bz2"; done
    python3 -B "$dir/test_score.py" | grep -qx ok
    say "plan, source, descriptors, arms, inputs and scorer valid"
