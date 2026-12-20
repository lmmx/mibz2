# Registration: does the long-word writer's gain reach `decode_parallel`'s fresh buffers?

20 December 2026. Claim `spell-long-fresh-transfer`; recipe `just bench-spell-long-fresh-i9`;
judge `bench/spell_long_fresh.py`. Written and frozen before any i9 data.

## The question

The owner's direction of 20 December (docs/journal/decisions.md), point 4: "the fresh-buffer
transfer test (a paired 10T x4 decode_parallel run toggling only the long-word writer flag),
and the distinct-block corpus from the wikidata-pq cutter (lmmx/wikidata-pq#241) pinned in
bench-data, alongside x4."

The long-word writer is P6/PB6: in `spell_settle`, one in-loop LONG copy (64-byte-stepped AVX2
`copy_long_avx2_bl64`, a portable fallback elsewhere) and a 64-byte-aligned loop, behind the
opt-in feature `spell-inline-long` (docs/journal/2026-12-19-worker-kernel-stack.md, Priority 3).
Its evidence is on the in-memory reader's fused route, where `par_fused`'s pool hands each
worker a recycled buffer whose pages are already resident: the planner put it at 0.977 of
`10t_par_fused`, and the VM at 0.946 (4 threads) and 0.976 (1 thread), with branch
mispredictions down 11%. `decode_parallel` writes every block into a fresh destination
instead, so the spelling's stores are the first touch of each page and pay its fault and
zeroing. Whether P6's saving survives that, or is a recycled-route effect, is the question.

## The contract

| | |
|---|---|
| source | `7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b` (the 0.5.34 candidate), in a worktree, with the recipe commit's `examples/ab.rs` (its diff kept as `harness.diff`) |
| builds | the same source and toolchain (Rust 1.99.1, `--locked --release`), two target directories: default features, and default plus `spell-inline-long`; the recipe stops if the two binaries are identical |
| arms | `mibz2-whole` (`decode_parallel`, whole output, hashed) from the default build as the driver, and `mibz2-whole@<flagged ab>` |
| threads | 10, unrestricted (every online CPU, nothing held), the settle from `bench/settle_policy.json`'s unpinned family (2 s while it reads VALID NOT CLEAN) |
| corpora | `wikidata-x4.bz2` (the pinned Wikidata corpus four times: 431 blocks, repeated; 838,800,784 bytes out), `wikidata-distinct.bz2` (`bench/wikidata-distinct.json`: 3,532 different blocks, 2,671,200,000 bytes out) and `wikidata.bz2` (x1) |
| rounds | 12; every run checked for the same output per corpus |
| budget | about 20 minutes: two builds, the corpora (the distinct chunks from `bench-data`, else Wikimedia while it serves the dump) and 72 timed runs |

The distinct-block corpus is the slice body of lmmx/wikidata-pq#241: the complete blocks but
the last of the first 256 MiB of `wikidata-20261214-all.json.bz2`, kept bit for bit as one
stream. `examples/cut.rs` is a port of that pull request's cutter; on the same prefix it
writes the same 268,259,591 bytes (SHA-256 `cfa7f4a4…`), which libbzip2 decodes to the
2,671,200,000 bytes the spec pins. The chunks are kept on `bench-data` by the
`Benchmark data (distinct Wikidata)` workflow, since Wikimedia serves the dump for only about
six weeks.

## The frozen decision rule

Per corpus, the paired geometric-mean wall ratio flag/default over the 12 rounds, with a
two-sided 95% Student-t interval (`release_preflight.paired_ratio_ci`). The verdict reads
**Wikidata x4 alone**:

- **TRANSFERS**: the interval lies wholly below 1;
- **REVERSES**: wholly above 1;
- **NO TRANSFER**: the interval contains 1.

The distinct corpus and x1 are classified the same way and reported beside it; they never
change the verdict. VOID: any run error, any corpus whose outputs differ between runs, or a
corpus with fewer than 12 complete paired rounds. One run; a class is never chased by a
rerun, and a VOID is rerun only for a named, fixed cause. Peak RSS is reported, not judged.

No verdict here changes a default. TRANSFERS makes the flag a candidate for the fresh-buffer
path, which would still have to pass PERFORMANCE-POLICY §§1-2c (primary and breadth
corpora, guards, RSS) on the production gate; NO TRANSFER or REVERSES keeps it where its
evidence is, and the worker-kernel-stack retention condition still governs whether it stays.

## Prediction

P6 removes a share of `spell_settle`'s branch mispredictions and a few instructions per
byte; nothing about it touches page provisioning. On fresh buffers the first-touch cost is a
fixed share of every block's spelling (the x4 core-ms ledger, 2026-12-17, put provisioning
as a floor the decoder can only move, not remove), so the saving should be diluted but not
reversed: **x4 about 0.985, NO TRANSFER at 12 rounds** (the 10T unrestricted interval on
x4 has been about ±1.5%). The distinct corpus should read the same ratio within noise, if
anything slightly closer to 1, since its blocks reach the spelling with colder caches. A
REVERSES on x4 would mean the 64-byte-stepped copy interacts badly with first-touch
(for example, splitting a fault across more stores), and would be worth a perf trace.

**Machine-code parity (PERFORMANCE-POLICY §4; added before any run).** This is a research comparison, so the rule applies. Both builds share one worktree, toolchain and command and differ only in `--features spell-inline-long`. Before timing, `bench/spell_long_fresh.py machine-code` disassembles both (archived under `machine-code/`). It requires the same instruction-set extensions in both builds' mibz2 code, and the long-word writer `spell_inline_long_avx2` present with AVX2 (%ymm) instructions in the flagged build only. If either fails, nothing is timed.
