# Deferred OutQ initialization: prospective physical screen

Registered 3 December 2026 before physical data. This is a bounded C1a / §2c
research transfer screen, not production adoption. Existing transpose STOPs and
#2437 VOID remain immutable. One attempt; no automatic retry or sample extension.

Question: does the separable zero-extra-heap `C2_defoutq` from #2440 improve its
original #2391 architecture on the physical i9 without credible primary harm
against shipped decoding? Worker-private and retained-slot variants remain
separate future work; this screen prioritises the smallest production lever.

Source: #2440 at master `6b4bcdfa17b7c9f056cdccd9c773a9f2bf77f56c`, including its existing
local source, #2391 dependency and current root shipped decoder. The source tree,
helper and executable hashes are archived. `physical-source-pins.json` freezes all
decoder, dependency, generator and helper trees/blobs; the runner verifies them
without requiring ancestry in a shallow workstation clone. No build-time source patching. Rust
1.99.1, ordinary release codegen, no RUSTFLAGS, full unpinned i9-10900K with 10
cores / 20 CPUs. One safe adapter invokes existing libraries only.

Arms: `ship` is current BzReader; `orig-a` and `orig-b` are identical
#2391 V2_a32_k12_dual2inl controls; `deferred` is local C2_defoutq. At budget 1
all decode sequentially. At 4/8/12 the research pools receive budget minus two
block workers, reserving a scanner and the calling consumer thread. The shipped
arm uses BzReader::parallel(budget) and reports its actual constructed worker
count. Thus equal requested budgets need not mean equal workers. No source
prescan or block construction is excluded. Compressed input is loaded before
timing; each fresh process times creation, decoding, output consumption and
teardown. Every repeat uses a newly constructed decoder. Research emits its
ordered complete chunks; shipped reads through a 1 MiB buffer. Timing consumes
all bytes without retaining a whole-input output allocation. Full SHA-256 and
length parity against libbzip2 is checked for every arm/cell before timing.

Existing forward_adopt input preparation supplies SHA-256-pinned Wikidata x4
and scale-4 text plus records/random/runs/pattern/onebyte. Primaries at 1/4/8/12;
secondary guards at 1/8. Nine paired rounds, deterministically rotating four-arm
order; two seconds settle per round. One shared repeat count from the fastest
warmup targets 0.2 seconds, capped at 64. No selective pair rejection. Deadline
900 seconds for measurements, expected full attempt 10–20 minutes including
build, preparation and parity. Partial grids are VOID. Archive warmups, every
wall/RSS/length/worker row, parity, host, inputs, source and toolchain pins.

Prospective telemetry contract: an explicit cpu_quota object with state unlimited
and cpus null is required, alongside unrestricted physical topology. Missing or
unknown quota is VOID. This screen does not require a throttled_ms field and
never substitutes zero for unavailable counters. This avoids #2437's known
producer/registration mismatch prospectively; it does not re-score that run.

Use existing paired log-ratio Student-t 95% intervals, with all contrasts
reported. A/A median outside [0.97,1.03] in any cell invalidates the whole attempt.
A lower confidence limit above one on any primary for deferred/original OR
deferred/shipped yields REGRESSES. TRANSFERS requires a primary interval wholly
below one in each comparison and no primary regression; otherwise INCONCLUSIVE.
All secondary point losses above 5% and RSS growth above 10% are listed as costs
requiring ordinary policy assessment, never erased or automatic adoption.
These are screen dispositions; §1–2 and independent C6/B5 where applicable,
current-source production port validation and release calibration still bind.

Effort cap: three hours for adapter, correctness repairs and one local smoke.
Physical run only after ordinary C1a/O2 review, exact green head and ordinary run /
queue ownership. The investigation owns no root recipe or queue path. Add the
existing recipe hook and queue only after admitting a run claim through ordinary
limits. Returned bundle must be digest-verified and scored at the frozen pin;
any production change is a later ordinary acquisition. SMOKE-NOT-EVIDENCE stays
explicit and cannot establish physical gain.
