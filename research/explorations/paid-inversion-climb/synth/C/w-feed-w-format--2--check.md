# Check: feed-w-format candidate 2, `fmt-injective-cert`

Checker: independent adversarial check, climb C, task feed-w-format. Inventor file:
[w-feed-w-format.md](w-feed-w-format.md) section 2.2.

**Verdict: STOP.**

- The body is exact. It is PROVED by a construction argument, which 1,229,087 exhaustive and random
  streams, the 16 captured symbol streams and the shipped binary's own dispatch on three blocks all
  confirm.
- It cannot reach the bar. On master the charged ceiling is 1.51 ms x1, 14% of 10.58, and the
  realistic saving is 1.04 ms.
- It is also not new. It is PR #3925's M2, the same line at the same call site (`9fb819ee:src/open.rs:3673`),
  whose callgrind delta of -22.1M Ir x1 was measured on wikidata.bz2. That PR sits inside the live
  `program-retained-ranks` hold's composition (map/live.md:347, :556, the "do not duplicate" list).
- The hold's own composition record says "#3925's M2 has no records left to check on this route"
  (`3e28f5db:frontier/deltas/2026-12-24-front-ranks-composed.md:8`). On #3940 head and on the stack in
  acceptance the saving is 0.
- Keeping it "for composition" would count the same piece twice.

Units: x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35 (pin 10ffe9de12b6; the base arm
differs only by the `pic_direct` hook in lib.rs, its STAGE.json has no patches), bar 10.58.

Evidence classes:
- PROVED: an exhaustive check, or a construction argument with its check named.
- PRICED: counts x a cited price.
- SCREEN: callgrind work ratios.
- UNKNOWN.

Search effort (about 84 s of Python) is never charged to the decoder. No wall time exists for this body.
#3925's VM timings are for M1+M2+M3 together.

| item | inventor | checker | class |
|---|---|---|---|
| exact on every input | PROVED (scaled model, cap 3; captures 16/16) | PROVED; the inventor's capture check is vacuous (section 1.3) | PROVED |
| removed work x1 | 18.36M Ir (1.125 Ir a record) | **21.43M Ir** (1.313 Ir a record; 21 instructions a 16-record iteration); #3925 measured **-22.1M** | PRICED (SCREEN ratio x exact count) |
| added work | <= 0.12 ms | **~0**: `is_injective()` is already set by the front, twice on the AVX2 path | PROVED (source) |
| ceiling x1 (master) | 1.25 | **1.51** (IPC 3 on #3925's 22.1M Ir) | PRICED |
| realistic x1 (master) | 0.9 | **1.04** (4-wide issue floor: 5.0 cycles a 16 records = 1.045) | PRICED |
| held-out regime (x1 n) | 1.3-1.7 | **1.87-2.71** (records/n 0.1396 against the x1 population's 0.0778, not the captures' 0.1009) | PRICED |
| on #3940 head 3e28f5db | 0 on `try_program_ranks`; 0.9-1.25 on fallback | 0 (no records check on its route); fallback only | PROVED (source) |
| on the composed acceptance stack | not considered | **0** (the piece is #3925 M2) | PROVED (source + hold record) |
| wall | — | 0.40-0.58 ms of 135.9 (0.30-0.43%) on master | PRICED (x 0.38534) |

## 1. Exactness (search for a counterexample): none exists

### 1.1 The argument

The candidate changes only how `inj` is computed in `try_program`. On master it is
`records_injective(recs)` (open.rs:3602); the candidate makes it `runs.is_injective() || records_injective(recs)`.
`construct_capped` uses `inj` only in the dispatch `QUEUE && injective && limit == LIMIT`
(open.rs:714). The body is therefore bit-identical on every input iff `is_injective()` implies
`records_injective(recs)` for every stream that reaches `try_program`. Where `is_injective()` is false, the
short-circuit evaluates the old predicate, so the old behaviour is kept.

- **Certificate.** `is_injective()` holds iff `seq_to_unseq[..eob-1]` is distinct (runs.rs:947-962). The
  bitmap parse writes `seq_to_unseq` strictly increasing over `n_in_use` entries and zero-fills the rest
  (block.rs:585-597), with `eob = alpha - 1 = n_in_use + 1` (block.rs:639). So the certificate is true for
  every parsed block, and the fallback is never taken on a real stream.
- **Front.**
  - The scalar front (runs.rs:998-1097) keeps an index list initialised to 0..255. A literal symbol s
    moves index `nn = s - 1` to the front. Non-EOB symbols are at most `n_in_use`, so `nn <= n_in_use - 1`
    and the list's first `n_in_use` slots stay a permutation of `0..n_in_use`.
  - A literal outputs `seq_to_unseq[list[nn]]` with nn >= 1, and the previous output byte is
    `seq_to_unseq[list[0]]`. The two indices differ and are both below `n_in_use`, where the map is
    injective, so the byte changes.
  - Zero runs extend the open record (runs.rs:1059, :1085), and records close CAP-first (runs.rs:1015-1021).
  - So adjacent records share a byte only across a 127 split whose first record has width 127. That is
    `records_injective` (open.rs:446-452).
  - The AVX2 front (runs.rs:1121-1360) uses the same list semantics on the byte list f0/f1/tail. Its
    `emit!`/`long!` fuse each literal with its following zero run and split CAP-first. Two shipped tests chain
    its records to the scalar front's: src/runs/tests.rs:1211-1220 checks each kernel's u16 `front` against
    `front_scalar` record for record, and :1420-1428 checks the compact u8 `front_compact` against the
    u16 `front` under the same kernel.
- **No stale flag.** Each front clears `injective` on entry (runs.rs:971, :1025, :1130) and sets it only on
  completion (:977, :1095, :1359). `records_mut()` clears it (runs.rs:290-295). `plan()` returns before
  `try_program` when the front errs (`front_compact(..).ok()?`, placed/contiguous.rs:151).
- **Lean.** No Lean law states the lemma. The list model is `mtfStep`
  (research/lean-bwt/LeanBwt/HillClimbCounts.lean:125), and the needed fact (a nodup list has L[s] != L[0]
  for s >= 1) is one step from `List.nodup_iff_injective_getElem` (cited at LeanBwt/AnnealBridge.lean:57).
  The proof here is the construction argument plus the exhaustive check below.

### 1.2 Checks (my own code: [scripts/fmt_injcert_check.py](scripts/fmt_injcert_check.py))

The checks use a 1:1 port of the shipped scalar front and an independent libbzip2-semantics reference decoder.
Each stream asserts three things:
- the front's records equal the 127-split maximal runs of the reference output;
- the run-level reference agrees with the byte-level one (all streams with n <= 4,096);
- the certificate implies `records_injective`.

| check | streams | adversarial content | result |
|---|---:|---|---|
| A1 exhaustive raw RUNA/RUNB/MTF symbol streams, nInUse 1-4, lengths up to 14/11/9/8 | 1,136,289 | real RUNA/RUNB digit groups (runs up to 32,766, so the 127 cap is crossed in 72,816 streams); `seq_to_unseq` zero-filled past nInUse, which duplicates byte 0 | 0 counterexamples; front == capped maximal runs in all |
| A2 exhaustive token streams, nInUse 2-4, <= 4 tokens, zero runs in {1,2,3,126,127,128,129,253,254,255,256,381,508} | 92,398 completed (73,116 refused RunTooLong, as the shipped front does) | runs exactly at, one below and one above each 127 multiple, adjacent to literals | 0 |
| A3 random streams, nInUse 1..256 | 400 | symbol 256 (MTF index 255) in 22 streams; runs to 5,000 | 0 |
| A4 negative control: `seq_to_unseq = [5,5,9]` (not producible by the parser) | 21,844 | — | certificate false; `records_injective` false in 13,405. The fallback is live and the test detects failures |
| A5 the 16 captured symbol streams, decoded through the front port with the bitmap's `seq_to_unseq` (sorted bytes of L) | 16 blocks | real blocks, nInUse 79-100 | 16/16 reproduce L exactly, records injective, certificate true |
| B1 shipped binary under callgrind (b1, b51, b379) | 3 blocks | the AVX2 front's real records | `construct_first_slot8` executed (self Ir 9,844 / 20,810 / 19,002). It is entered only when `inj` is true (open.rs:714), so the binary's own `records_injective` returned true |

Edge cases:
- **Primary row, periodic and multi-cycle blocks, the LIMIT cut, RLE1.** Neither predicate reads p, the
  cycle structure or the text. `try_program`'s p and cap checks run before `inj` is computed and are
  unchanged.
- **Block edges.** The opening zero run (record byte `seq_to_unseq[0]`) and trailing runs are covered by
  A1-A3.
- **Code safety.** No unsafe code is added; B5 is not triggered.

### 1.3 The inventor's evidence, re-read

- Their exhaustive model (`fmt_bound.py:mtf_exhaustive`, reproduced: 123,039 cases) is a scaled one: cap 3,
  index 0 as a single repeat, no RUNA/RUNB digits, no zero-fill past nInUse and no symbol 256. It checks the
  lemma, not the shipped encoding.
- Their "captures injective 16/16" is **vacuous**: `records(L)` cuts L's own maximal runs, so it satisfies
  `records_injective` for every byte string. A5 above replaces it with a decode of the captured symbols.

## 2. Counts and prices, reproduced and corrected

Reproduced exactly: open.rs:446-452 holds 318,583 Ir over the three blocks (63,443 / 132,289 / 122,851),
with Bc 0. Over 283,147 records that is 1.125 Ir a record, or 18.36M x1.

But the loop is not only those lines:
- `objdump` of the `try_program` copy (0x741b0-0x7420d) gives 21 instructions per 16-record iteration:
  4 movdqu, 2 pxor, 2 psubusw, 4 pcmpeqw, 2 pand, 2 pandn, 2 por, add, cmp, jne. The copy follows
  open.rs:3599 and placed/contiguous.rs:154 in the line table.
- Callgrind charges the add/cmp/jne to `iter/adapters/zip.rs:300,304` inside
  `<Decode>::epoch::{closure#0}`, where `try_program` is inlined. Its branch count is records/15.98 in
  every block.
- So the loop costs **1.3130 Ir a record** (1.3131 / 1.3131 / 1.3127). That is 21.43M Ir x1 over the exact
  16,320,934 records (map/stops-b.md:1127), 14% above the inventor's figure. #3925 measured -22.1M on the
  whole wikidata.bz2.

Time (i9-10900K, Skylake-class, 4-wide, 4.881 GHz):
- The 21 instructions are 20 fused uops (cmp+jne fuse), so 5.0 cycles an iteration. The 14 vector-ALU uops
  on p0/p1/p5 need 4.67 cycles and the loads 2. Loop-carried chains are 1-cycle `por`s.
- The loop needs 32 B of records an iteration (6.4 B a cycle), well inside L2/L3 streaming. It is
  issue-bound: **1.045 ms x1** (1.078 on #3925's Ir).
- At IPC 3 it is 1.463 (1.509). A deliberately generous upper bound is Pass 1's whole-loop price of
  0.0817 ns an Ir (synth/CAL/C3-check.md:189), which gives 1.75. That price belongs to a dependent,
  store-bound loop and does not apply here.
- Added work is about zero. `is_injective()` is already computed by the front (runs.rs:977 and :1359, so
  twice per block on the AVX2 path). The guard is one byte load and one always-taken branch a block:
  0.02 us x1, plus at most 233 x 3.65 ns = 0.85 us if each block mispredicted it once. The inventor's
  0.12 ms is a harmless overcharge.

Savings:
- **Ceiling 1.51 ms x1.** The shipped loop at IPC 3 on the measured Ir, with the added cost at its floor
  of 0.
- **Realistic 1.04 ms x1.** The issue floor of the removed loop (1.045).
- Held-out regime: the per-record work is the same. Records/n is 0.1396 on the distinct-dev captures
  against 0.0778 for the x1 population (16,320,934 / 209,697,662), 1.79x. The inventor scaled by 1.38
  against the 8 x1 captures, which over-represent records (0.1009). This gives **1.87-2.71 ms** at x1 n.
- Wall: 0.40-0.58 ms of 135.9. Every figure is below the bar.

## 3. Prior records, STOPs and live holds

- **Identical prior record: PR #3925 M2** (research/front-half-0535-stages, head 9fb819ee, open draft).
  - Its body: "M2 (`src/open.rs` `try_program`): Reuses `runs.is_injective() || records_injective(recs)`,
    matching `invert_runs` and `invert_and_unrle_runs`."
  - Its callgrind on wikidata.bz2 (233 Open): "`try_program` self: `38.2M -> 16.0M` Ir (`-22.1M`, `-58.0%`)".
  - The line is `9fb819ee:src/open.rs:3673`. map/live.md:347 lists it as "M2 injective fast path
    (+22.2M) ... composed into #3940". The inventor's file does not cite #3925.
- **Live hold** `decoder-composition--program-retained-ranks` (b53a809f, to 24T21:02:49Z):
  - map/live.md:556, under "Open or promising: ... do not duplicate", lists the composed stack in
    acceptance: "#3940 `front-ranks` + #3925 M1-M3 + #3628".
  - The hold's composition record states that "#3925's M2 has no records left to check on this route"
    (`3e28f5db:frontier/deltas/2026-12-24-front-ranks-composed.md:8`). On #3940 head, `plan()` takes
    `try_program_ranks` (`3e28f5db:src/placed/contiguous.rs:150`, `src/open.rs:3700`), which runs no
    records check. The unguarded `try_program` (`:3681`) survives only as that route's fallback (`:178`).
  - So the candidate's increment over the baseline a Pass-1/records candidate must be timed against is
    exactly 0.
  - It builds no second producer of records or `ret_start`, so it does not breach the hold. It is
    already the hold's business.
- **STOPs.** stops-a/b/c record no STOP of this change. stops-b.md:214 (L105 "V2 (`records_injective`
  guard) ADOPTED ... 2026-12-07") is the origin of the predicate this guard short-circuits, not a
  verdict on it. The binding fact here is not a priced obstruction. The ceiling is 14% of the bar, and the
  piece is owned.

## 4. State bookkeeping and charges

| term | what it is | charged |
|---|---|---|
| state that keeps the result exact | `Runs.injective`, 1 bool a block (runs.rs:166-168) | — |
| producing it | `seq_is_injective` over <= 100 used bytes a block, already run by the shipped front (twice on AVX2) | 0 marginal (at most ~0.01 ms x1 if counted, already inside the 32.537 mtf stage) |
| identifying the subset on the whole set | the certificate holds for every block (bitmap parse) | the same 0 |
| consuming it | 1 load + 1 branch a block in `try_program` | 0.02 us; <= 0.85 us of mispredicts |
| fallback | `records_injective` when the certificate is false: unreachable from the parser; exact when reached | 0 on real streams |
| memory | one sequential read of the records removed (32.6 MB x1, L2/L3-resident: the front wrote them immediately before) | no IMC change expected (Bound E2 unaffected) |
| lost prefetch | the check currently warms the records for Pass 1, which reads them next; Pass 1 streams them itself without it (2 B a record against 25.9 Ir a record) | UNKNOWN, bounded by the removed loop's memory component; likely ~0; it can only lower the realistic figure |
| first touch, CRC, RLE1, stores | output unchanged | 0 |
| layout | a one-line change in the inlined `epoch` closure can move code alignment on a JCC-erratum part (the project times default and jcc32) | UNKNOWN; larger than the 0.3-0.4% effect, so the piece cannot be measured alone (#3925 timed M1-M3 together) |

## 5. Novelty and duplicate

- **Recombination: true.** It reuses an existing guard at a third call site. Master already guards
  `invert_runs` (open.rs:2644) and `invert_and_unrle_runs` (:2708).
- `InjCert` (types.md:42) is not a new artefact type. It is the existing `Runs.injective` / `Runs::is_injective()`
  (runs.rs:166-168, :195-204), produced by `seq_is_injective` (runs.rs:947). No new typed operation or
  representation is introduced.
- **duplicate_of: w2.** The pool's w2 is this cell's own STOP (`fmt-cell-bound`), whose table row 1 is this
  mechanism at the same price. Outside the pool, the exact duplicate is PR #3925 M2.

## 6. Judgement

- **Plausibility** that a body of this shape saves >= 10.58 ms x1 on x1 and held-out: **0.0**. The removed
  loop cannot cost more than about 2.3 ms x1 even at IPC 2 (22.1M Ir), and it is 0 on the held stack.
- **Uncertainty: 0.05.** The instruction count is exact and the issue model is tight. Only Pass 1's
  prefetch interaction and layout are UNKNOWN, and both are sub-millisecond.
- **Refine hint:** none as a candidate. Drop `fmt-injective-cert` from the composition pool. Any
  master-only composition that omits #3940 should credit PR #3925 M2's measured -22.1M Ir, which is
  1.04-1.51 ms x1, rather than carry this piece as new.

## 7. Witness

Command (from /home/user/mibz2):

```
python3 research/explorations/paid-inversion-climb/synth/C/scripts/fmt_injcert_check.py
```

- Script sha256 c506c38f3c313b3460d850a492bb32714463c4e233bd4be11535fa499ae354c9. Runtime 84 s. It
  prints and writes nothing.
- Inputs:
  - captures (MANIFEST.json sha256 0f1778b2515f4eee...);
  - /home/user/scratch/pic/calib/cg-b{1,51,379}.out (sha256 15d982666542eb5b / 4c2f5ff1db034ebe /
    9ac53f772004dfe5);
  - the base arm binary `target-default/release/examples/pic_call`, sha256 963f35af0c8d2d99..., read with
    objdump only;
  - source at /home/user/scratch/pic/base (pin 10ffe9de12b6). Prior heads are read with `git show`:
    3e28f5db (#3940) and 9fb819ee (#3925).
- Key output lines:

```
A1 raw streams nInUse 1: lengths <= 14, 32,766 streams, cap-split in 32,640, ... counterexamples 0
A1 raw streams nInUse 2: lengths <= 11, 265,719 streams, cap-split in 33,927, ... counterexamples 0
A1 raw streams nInUse 3: lengths <= 9, 349,524 streams, cap-split in 5,070, ... counterexamples 0
A1 raw streams nInUse 4: lengths <= 8, 488,280 streams, cap-split in 1,179, ... counterexamples 0
A2 token streams nInUse 2/3/4: 18,302 / 29,868 / 44,228 streams (RunTooLong 23,068 / 24,372 / 25,676), counterexamples 0
A3 random streams: 400 streams (nInUse 1..256, runs to 5,000), front errors 0, cap-split in 393, symbol 256 used in 22, counterexamples 0
A4 negative control s2u=[5,5,9]: certificate False; 21,844 streams, records_injective false in 13,405
A5 captures: 16/16 reproduce L from their own symbols with the bitmap's seq_to_unseq, and the front's records are injective
A total: 1,229,087 streams, counterexamples 0
B1 b1: records 56,386; loop Ir 74,042 (open.rs:446-452 alone 63,443); zip.rs:300 branches 3,529 = records/15.98; Ir a record 1.3131; construct_first_slot8 self Ir 9,844
B1 b51: records 117,560; loop Ir 154,373 (132,289); branches 7,356; Ir a record 1.3131; construct_first_slot8 self Ir 20,810
B1 b379: records 109,201; loop Ir 143,350 (122,851); branches 6,829; Ir a record 1.3127; construct_first_slot8 self Ir 19,002
B3 objdump 0x741b0-0x7420d: 21 instructions a 16-record iteration: movdqu 4, pxor 2, psubusw 2, pcmpeqw 4, pand 2, pandn 2, por 2, add, cmp, jne
C1 removed Ir x1: 1.3130 x 16,320,934 = 21.43M (inventor 18.36M; PR #3925 measured -22.1M on wikidata.bz2)
C1 time removed: issue floor 5.00 cycles / 16 records = 1.045 ms (1.078 on #3925's Ir); IPC 3 = 1.463 ms (1.509 on #3925's Ir)
C3 ceiling (IPC 3, #3925 Ir) 1.51; realistic (issue floor, my Ir) 1.04; bar 10.58: 14.3% of the bar
C4 records/n: x1 population 0.0778, x1 captures 0.1009, distinct-dev 0.1396; held-out-proxy saving at x1 n: 1.87-2.71 ms
C5 wall (single stage x 0.38534): 0.40-0.58 ms of 135.9 (0.30%-0.43%)
```

- Inventor reproduction: `python3 -B -c "import fmt_bound as M; print(M.mtf_exhaustive())"` from
  synth/C/scripts gives 123,039. `fmt_cg_lines.total` over `src/open.rs:446-452` gives
  63,443 + 132,289 + 122,851 = 318,583 Ir, which is 1.1252 Ir a record over 283,147 records.
