# Forward Slot4 transfer experiment

Physical i9 wall-time benefit is **unknown**. This is the executable §2c screen
for #2380's forward Slot4 composition against `OpenCells`, with production
scheduling at 4/8/12 requested threads and a forced one-worker diagnostic.
The research source itself is unchanged. This harness adds no unsafe code.

Run locally for functional checking (not performance evidence):

```sh
bash research/composition-probes/forward-slot4-i9-transfer/run.sh --smoke
python3 -m unittest discover -s research/composition-probes/forward-slot4-i9-transfer
```

Physical dispatch must use the existing workstation queue after the ordinary
`forward-slot4-i9-transfer-run` claim is admitted and acquired and the shallow root recipe is
integrated. The only root recipe wiring is `import "research/composition-probes/forward-slot4-i9-transfer/recipe.just"`. `run.sh` makes one new result directory and bundles it through the
existing `bench/bundle.sh`; `screen.py OUT --score` reproduces a returned verdict.
No manual workstation action or new runner is needed. Read `registration.md`.

Validation on the VM: release build and clippy with `-D warnings` pass; seven tests
cover full bytes across concatenated streams at 1/4 threads, malformed-input
error parity, missing/duplicate pair rejection, matched worker counts, small
wall gains, primary harm, secondary/RSS repair, and inconclusive results.
The complete smoke recipe generated inputs, verified eight arm/cell outputs,
measured 16 observations, bundled, and reproduced `SMOKE-NOT-EVIDENCE` from raw
rows. `smoke/` preserves those functional receipts; they never establish i9
transfer. Its source hashes identify the pre-readback-helper build; later edits
add strict physical toolchain/readback checks and warmup retention, not decoder
changes. Root source and candidate implementations remain pinned by git.

The existing #2408 screen covers different fused architectures. This screen
isolates the unfused forward kernel under shipped scheduling and must not be
silently combined with or substituted for those results. Queue acquisition and
physical readback remain unfinished obligations of the run claim.
