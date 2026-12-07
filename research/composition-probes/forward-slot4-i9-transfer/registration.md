# Forward Slot4 physical transfer screen

Frozen before physical data, 3 December 2026. Diagnostic C1a, not production
adoption. Question: does #2380's `Ctrl_Fwd_Sota` retain an end-to-end elapsed
wall-time gain on the physical i9, under the shipped scanner and scheduling?
VM CPU gains remain diagnostic; physical benefit is unknown.

Candidate: `OpenFwdSotaCells`, `LIT_FAST=false`, LIMIT=16, Slot4 + OverlaidAos6 +
DecoupledFwd K=8/S=32/B=128/SLAB=2048, from merged #2380 (`593445975a73a244f99bb7db1db8062a8a5b373d`).
Matched baseline: root `OpenCells`. Both are linked from one exact ready commit;
initial dependency pin is `c70915b1bb9dd27d294d0d3f9f11f757908f8f00`.
No source copied, no new unsafe code, no production edits. The existing #2408
screen measures different #2391/#2392 architectures; it does not measure this
unfused forward kernel under shipped scheduling.

Both arms use `BzReader::parallel_lazy_as` at requested 4/8/12 threads, preserving
production's plan, trim, slots, scanner, CRC/error handling and delivery. At 1,
both force one lazy worker (`parallel_workers_with`, 4 slots): this is a kernel
diagnostic, not a claim about shipped 1T dispatch. Record actual worker counts.
Input is loaded before timing. Each repetition times decoder creation, all scan,
MTF, construction, BWT, RLE1, CRC, output delivery through a reused 1 MiB buffer,
and decoder teardown. Nothing is prescanned or preconstructed. Each observation
is a fresh process. RSS includes compressed input and all decoder buffers.

Inputs use existing `forward_adopt.prepare_inputs`: SHA-256-pinned Wikidata x4
(839 MB decoded) and `ab gen` scale-4 text/records/random/runs/pattern/onebyte.
Wikidata and text at 1/4/8/12; other guards at 1/8. Before timing every arm/cell,
stream its complete output and compare SHA-256 and length with Python libbzip2.
Invalid streams must produce failure for both arms in local smoke verification.

Nine adjacent paired rounds per cell, deterministic alternating AB/BA. Choose
one shared repetition count from the faster of both warmups, targeting 0.2 s,
capped at 64; record it. Two seconds settle before each pair. Unpinned full
10-core/20-thread i9-10900K only, no CPU quota. Record CPU/topology/toolchain,
source and executable SHA-256, environment facts, inputs, raw wall and RSS rows.
One finite run, expected 10–15 minutes including warmups and builds. Hard screen
measurement deadline 15 minutes; incomplete rows yield VOID, never a partial pass.
No automatic retry, selective pair rejection or sample-count extension.

Analysis uses existing paired log-ratio Student-t 95% intervals. Any primary
cell whose wall CI lower end exceeds 1 is REGRESSES and blocks porting. Otherwise
TRANSFERS requires a CI upper end below 1 on Wikidata at 8 or 12 plus complete
valid evidence; absent that result is INCONCLUSIVE. Report all secondary point
ratios and RSS. Any secondary >5% (random >6%) or RSS >10% makes the architecture
NEEDS-REPAIR even if primary transfer is detected; it is not adoption. No new
minimum gain threshold and no reinterpretation of historical frozen verdicts.
Smoke mode is always SMOKE-NOT-EVIDENCE. Final §1–2 acceptance remains separate.

Effort budget: one implementation/smoke cycle with necessary correctness repairs,
up to 3 hours; one physical attempt after normal review and queue acquisition.
Queue ownership, ready dispatch and root recipe integration remain outside this
programme investigation and require the ordinary run claim. No manual owner step
or new runner infrastructure. Returned immutable bundle must be hash-verified,
analysed at its exact pin, and dispositioned before any production port.
