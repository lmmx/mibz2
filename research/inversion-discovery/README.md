# Inversion discovery: a persistent algorithm-discovery campaign for exact bzip2 inversion

Owner direction (24 December 2026, verbatim scope in BRIEF.md): search the mathematical space for a
fundamentally cheaper route from the BWT/run structure to the checked bytes. Local research only: no
i9 measurements, CI jobs or PRs. Checkpoints go to this session's work branch
(`claude/peaceful-hamilton-f8pwye`, no PR; no workflow triggers on non-master pushes).

## Method (owner-directed loop)

PRICE -> minimal edit -> targeted test/reference replay -> verdict. Two levels:

1. **Wide, build-free fan-out** (workflow agents): each proposes one distinct exact mechanism, derives its
   charged ceiling from captured traces, Lean laws, measured primitive prices and the hole pricer, and
   writes a compact candidate specification or STOP to its own file under `rounds/RN/`.
   Independent checkers attack exactness and charging; reviewers rank survivors.
2. **Narrow native lane** for the top one or two: a minimal standalone constructor/replay harness with
   incremental release builds only. Full validation only on a candidate that qualifies for integration.

## Layout

| path | what |
|---|---|
| BRIEF.md | problem, conventions, budgets, tested premises, shared inputs (map part 0) |
| MANIFEST.md | round manifest: completed / running / rejected / untested mechanisms, pins, replay |
| LOG.md | append-only campaign log |
| map/ | foundation map parts (one-time shared input) |
| rounds/RN/<slug>.md | one file per mechanism: candidate, derivation, charged budget, counterexamples, verdict |
| rounds/RN/<slug>/ | that mechanism's scripts and raw outputs |
| rounds/RN/checks/ | independent checks and reviews |
| tools/blocks.py | numpy loader for the captures |
| harness/ | capture + baseline harness (Rust, built once) |
| holes-output.txt, baseline-vm.csv | hole-pricer output; VM baseline of Open `invert_runs` |
| data/ | captures (gitignored; rebuild below) |

## Replay of the shared inputs

```sh
bash bench/corpus.sh                       # corpora/wikidata.bz2, SHA-256 82f65ace... (needs lbzip2)
cd research/inversion-discovery/harness
cargo build --release
./target/release/inversion-discovery-harness extract ../../../corpora/wikidata.bz2 ../data/wikidata
cd .. && python3 tools/blocks.py           # self-test: n, r, m equal the cost map, 0 mismatches
```
Hole pricer: `git worktree add --detach W origin/claude/exciting-shannon-0vsbqx` (e7c6cb45), then
`python3 W/research/explorations/synth-operation-holes/holes.py`.
