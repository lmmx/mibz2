# Selective Partial Contraction with Open-Run-Skipping Fallback

Standalone `#![forbid(unsafe_code)]` capability investigation for `decoder-composition--selective-open-fallback`.

## Contents

- `registration.md`: Frozen pre-data contract, theorem, controls, and strict C2 decision rules (commit `0e23a5049023b28ec8a56db8749a5e93ae922b61`, SHA-256 `51f69f4693fb0a081701b1afa30a57dc5958db94f27cb9ec5efecda41d38aaa5`).
- `src/lib.rs`, `src/main.rs`, `src/open_core.rs`: Barrier-Safe Open-Embedded Hybrid Product (`OpenHybridContract`), Stage 0 exhaustive proof verifier, bounded-slab 4-lane emitter, `UnifiedTop3OpenHybrid` (Q1), `pi_open` graph structural census, and paid online selective contractors `V1`–`V5` (frozen implementation commit `e7711e49d9f4e8b64a0b9d44d1e4993c0d8dee3c`).
- `gen_guards.py`: Deterministic guard corpus generator (`guard_text`, `guard_runs`, `guard_random`, `guard_records`).
- `LOG.md`: Append-only investigation log with Stage 0, Q1, and Q2 phase ledgers, raw summary tables, and strict C2 verdicts.
- `findings.tsv`: Structured findings (`operation`, `observation`, `obstruction`) for molecular circulation (`frontier/CAPABILITIES.md`).
- `data/`: Raw TSVs, environment metadata, frozen binary SHA-256s, Stage 0 verification log, and `MANIFEST.sha256`.

## Reproduce

```sh
# 1. Build wikidata.bz2 from origin/bench-data (exact SHA-256 82f65ace...) and guards
python3 research/composition-probes/selective-open-fallback/gen_guards.py /tmp/sof-corpora .

# 2. Verify formatting, lints, and Stage 0 exhaustive theorem tests
cargo fmt --check --manifest-path research/composition-probes/selective-open-fallback/Cargo.toml
cargo clippy --release --all-targets --manifest-path research/composition-probes/selective-open-fallback/Cargo.toml -- -D warnings
cargo test --release --manifest-path research/composition-probes/selective-open-fallback/Cargo.toml

# 3. Run Stage 0 census, Q1 prebuilt oracle, Q2 paid online end-to-end, and guards
cargo build --release --manifest-path research/composition-probes/selective-open-fallback/Cargo.toml
BIN=research/composition-probes/selective-open-fallback/target/release/selective-open-fallback
taskset -c 0 "$BIN" stage0 /tmp/sof-corpora /tmp/sof-out
taskset -c 0 "$BIN" q1 /tmp/sof-corpora /tmp/sof-out 11 baseline
taskset -c 0 "$BIN" q2 /tmp/sof-corpora /tmp/sof-out 11 baseline heldout
taskset -c 0 "$BIN" guards /tmp/sof-corpora /tmp/sof-out 11 baseline
```
