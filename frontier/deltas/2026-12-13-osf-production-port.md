claim: decoder-composition--osf-production-port
by: claude-code
outcome: partial
evidence: [record](../../research/composition-probes/osf-production-port/README.md), branch research/osf-production-port

**What was asked:** advance the one paid winner of `bench-pshl-flat-tour-i9` toward adoption. That winner is #3200's `OSF` (0.8563× PSHL, DRAM −9.7%, #3213).
**What changed:**
- `OSF` is ported into `src/` behind a non-default `out-scratch-flat` feature. There is no `unsafe`, the default build's paths are unchanged, and the fallback is exact inside Open.
- The two modules are generated from the measured overlay by exact line ranges (`extract.py`).
- Library suite: default 226/0, feature 223/0, with `pooled-division` and `compact-flat` 235/0. `clippy` is clean.
- Five tests on the stock construction's internals are resolved under the feature with their output assertions kept, and a new test covers `OSF`'s outputs on every adversarial column set.
- End to end: 12/12 byte-exact and 48/48 damaged replies identical to stock. The feature is engaged at 0.921× stock on the VM pool.
**What's next:** independent exact-head review; then one frozen composed i9 run of this port with `pshl-memory-relief`'s incremental discovery against PSHL; then off-Wikidata confirmation before any C6 step.
**Caveats:** research feature only; no default or adoption claim. The `mux` liveness control does not exercise this path. A CI job for the feature is owed before adoption.
**Incidents:** none

Utility: 3 | Puts the only fully paid Flat/Tour winner in `src/` as reviewed, tested code, ready for the composed physical run.
