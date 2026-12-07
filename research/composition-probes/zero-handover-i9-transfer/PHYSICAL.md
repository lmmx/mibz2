# Zero-handover bounded-pool physical transfer screen

Registered 3 December 2026 before measurements. This C1a / §2c diagnostic tests
one minimal candidate from #2436, `v_pool_inllong_cap8`, against its #2391
original and the shipped decoder. It does not qualify a production default.
Historical #2422 losses and #2436 VM findings remain unchanged. Physical wall
transfer is UNKNOWN until one complete archived target run is read back.

The near-term decision is whether the bounded pool and its existing guard routing
merit a production port, a narrower rescue, or deferral. This is the combined
#2436 candidate, not a factorial attribution to its individual pool levers. The
cap10 and Dual2 variants are deferred rather than multiplied into this first
screen. The current model points to construction/scan interaction; this candidate
changes their parallel execution and must pay their combined costs.

## Frozen contract

- Source baseline is master `c3f466c2230dc50dc06b056801434cefa84714d7`.
  `physical-source-pins.json` pins the shipped decoder, all transitive path
  dependencies, input generator and scoring helpers by Git tree/blob identity.
  Verify `HEAD:path`, so a depth-one workstation checkout is sufficient. The
  adapter, executable, registration and complete checkout identity are archived.
- Rust 1.99.1, ordinary release codegen, no RUSTFLAGS, full unpinned physical
  i9-10900K (10 cores, 20 CPUs). Explicit unlimited CPU quota is required;
  missing/unknown quota is VOID. No unavailable counter becomes zero. This
  default-build transfer does not claim a JCC-aligned physical result.
- Arms: `ship` uses BzReader; `orig-a` and `orig-b` both use the unchanged #2391
  overlapping `V2_a32_k12_inllong` pool; `bounded` uses #2436
  `WorkerConfig::m1_inllong()` and `PoolConfig { max_workers: 8, ..default() }`.
  The latter includes its existing 8 MiB ready budget, adaptive inflight slots,
  LIFO reuse, SegGate and small-stream route. No decoder source is patched.
- Budgets 1/4/8/10/12 mean total OS-thread ceilings. At 1 every arm is sequential.
  Original parallel pools get budget minus two workers, reserving their scanner
  and calling consumer. Bounded pools get budget minus one and retain their
  8-worker cap; the calling thread scans and consumes. Small streams may spawn
  zero workers. Shipped uses its actual `BzReader::parallel(budget)` plan.
  Record actual constructed/spawned workers; equal budgets need not yield equal
  worker counts. This corrects the ambiguity of historic worker-labelled grids
  prospectively, without rescoring them.
- Load compressed input before timing. Time decoder creation, all discovery,
  validation, construction, decode, CRC, ordered consumption and teardown in a
  fresh process. No precomputed block map or output is supplied. Each repeat
  constructs a fresh decoder. Research consumes ordered chunks; shipped reads
  through its ordinary 1 MiB buffer. No whole-input output buffer is retained.
  Verification writes every output byte and checks SHA-256 plus length against
  libbzip2. Record isolated process peak RSS, wall, workers and process CPU.
  CPU includes child process setup/input loading, divided by repetitions; it is
  diagnostic and never substituted for the in-driver elapsed wall metric.
- Inputs use the existing pinned `forward_adopt.prepare_inputs`: Wikidata x4,
  scale-4 text/records/random/runs/pattern/onebyte. Wikidata AND text are primary,
  both at 1/4/8/10/12; five secondary guards at 1/8. No changed corpus weights.
- Nine paired rounds, deterministic rotating four-arm order, two-second settle
  before each round, shared repetition count from the fastest warmup targeting
  0.2 seconds (1..64). Archive every row and warmup. No pair deletion or retry.
  Full-grid parity precedes timing. One 900-second measurement budget; expected
  complete attempt 10–20 minutes including builds/preparation/parity. Partial,
  duplicate, non-finite or mismatched rows are VOID, never a partial PASS.

## Frozen readback and decisions

Use the existing paired log-ratio Student-t 95% intervals. Report every cell for
bounded/original and bounded/shipped, both relative and absolute wall/CPU/RSS.
A/A original-b/original-a median outside [0.97,1.03] in any cell invalidates the
whole attempt. A primary wall lower CI above one in either contrast records
REGRESSES. TRANSFERS requires a primary wall upper CI below one in both contrasts
and no primary harm; otherwise INCONCLUSIVE. Secondary point losses above 5%
and RSS growth above 10% remain visible costs for ordinary policy assessment.
Record paired RSS intervals as well, so a potential memory benefit is visible
without treating it as a speed gain. A credible primary wall loss blocks adoption.

TRANSFERS calls for the smallest ordinary production port/validation justified
by complete evidence; memory benefit without wall loss also receives assessment
under §2. REGRESSES calls for a causal bounded rescue only if the value warrants
it, otherwise defer. INCONCLUSIVE/VOID are not adoption permission. #2436's earlier
all-high-count/one-percent/monotonic research target remains historical; this new
paid equal-budget question cannot silently rewrite its answer or production policy.

Effort budget: three hours for adapter, focused correctness fixes and local smoke.
Local smoke is explicitly SMOKE-NOT-EVIDENCE and cannot establish target transfer.
One physical attempt, no automatic rerun. Integrate reviewed green recipe and
acquire ordinary run/queue scope before ready signalling. The investigation itself
owns no root recipe, queue or production path. A queued run is a handoff: verify
the returned bundle digest, score at its exact frozen pin and record disposition.

## Pre-physical source refresh (3 December 2026)

After the local smoke, master telemetry repair #2448 and CI repair #2426 landed.
The `examples` pin is refreshed to the merged current tree for `ab env --facts`;
no decoder or research dependency source changed, and no physical data exists.
The original registration/smoke remains at 2edce4d8. All protocol, budgets and
decision rules above are unchanged. This prospective refresh avoids knowingly
queueing an obsolete telemetry producer.

Pre-physical implementation audit in #2456 tightens enforcement of the unchanged
900-second measurement cap: every warmup now receives the remaining deadline,
like every timed call. The old per-warmup 120-second limit could overrun that cap
near its end. A focused regression test covers remaining-time and expired-time
behavior. No physical data, retries or decision-rule changes are involved.

## Physical readback (6 December 2026): VOID

The single permitted attempt ran from ready pin `fd3bc244` on the i9-10900K
(16:45:18–16:57:25Z; full 10-core/20-CPU topology, cgroup v2 quota `unlimited`,
no throttling). The returned bundle
`evidence:zero-handover-transfer/20261206T164523Z.tar.gz` (commit `a0891413`)
matches its recorded SHA-256 `9b6d83e1…4084`. Parity passed and the grid is
complete: 720 rows, 20 cells × 4 arms × 9 rounds.

**Frozen verdict: VOID.** The A/A gate fails in two secondary cells, `runs/8`
(orig-b/orig-a median 1.225) and `onebyte/8` (1.056). Both are one-block streams
decoding in 2–10 ms per repetition, where the original pool still spawns six
workers and per-call thread start-up jitter (3–12 ms) dominates. Every primary
A/A cell lies within [0.990, 1.005]. Per the frozen rule the whole attempt is
invalid; there is no rerun.

`readback.py` applies the frozen analyser unchanged, then describes the rows
with the A/A gate disabled; `data/i9_readback_fd3bc244.txt` and
`data/i9_score_fd3bc244.json` hold both. That description is **diagnostic, not
a verdict and not adoption permission**:

- Against shipped decoding the bounded pool loses primary wall at moderate
  budgets with tight intervals: Wikidata 1.212× [1.202, 1.222] at 4 threads and
  1.074× at 8; text 1.356× at 1 and 1.202× at 4. It gains on text only from 8
  threads (0.91–0.95×). Against its #2391 original it gains at 4 threads
  (0.68×, mostly the extra worker it is allowed) and loses Wikidata at 10–12
  (1.11–1.14×).
- Its memory benefit is real where it was designed: peak RSS 0.79× shipped on
  Wikidata at 8–12 threads, 0.6–0.7× on the incompressible guards.
- Its small-stream route (zero workers on `runs` and `onebyte`) makes those
  guards 2.5–3.7× faster than shipped at 8 threads, because shipped
  `BzReader::parallel(8)` pays thread start-up on one-block streams (runs 5.7 ms
  versus 2.3 ms at one thread). Separately, every research arm decodes the
  `pattern` guard 4.5–6.7× faster than shipped at both 1 and 8 threads (shipped
  19.5 ms at one thread versus 2.9–3.5 ms); the cause is not established here.
- At one thread the research sequential path is 0.766× shipped on Wikidata
  (1.022 s versus 1.311 s), independently replicating #2565's U10 single-thread
  finding (0.777×) on a different build and attempt.

**Disposition: defer.** A clean rerun of this grid could at most turn VOID into
REGRESSES, since the primary wall losses against shipped are far outside every
A/A interval; under §2 a credible primary loss blocks adoption, and the memory
gain does not buy it back. No rescue of the combined pool is justified. Two
narrower openings are recorded for ordinary selection, not taken here: a
sequential route for one-block streams in the shipped parallel reader, and the
single-thread block path already being ported under #2565.
