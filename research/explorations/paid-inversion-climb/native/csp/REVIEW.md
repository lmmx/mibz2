# Independent review: native CSP body (tier L)

Reviewer record for the native lane of `explore--paid-inversion-climb` (INV = this investigation's
directory). The body was written by another worker; its notes (`BUILD.md`) were not relied on: every
claim below was re-derived from the source, the specification and runs made here.

**Verdict: pass.** The body is exact and memory-safe on everything I could construct, keeps the tier
rule, and its binaries are the product of the pinned patch. Nothing unsound or inexact remains in the
body. One process hazard of the shared build directory (section 5, H1) affects how *any* tree is built
under map/harness.md 4.3, not this body; it did not touch these binaries. No timing judgement is made
here (that is the decision bar's, from paired rounds).

Reviewed objects:

| object | identity |
|---|---|
| patch `native/csp/cand_kernel.py` | sha256 `e8fa2dbdf5749baf37deff26fc7a9723097d65e3f9662835ece06277168ec9d0` (embedded SOURCE `7e9dd3d7...`, checked by the script) |
| clean tree `/home/user/scratch/pic/kernel/cand-csp-final` | STAGE.json: pin `10ffe9de12b6`, kernel_patch.py `d08f02b2...`, cand_kernel.py `e8fa2dbd...`; `src/open/hole_replay/candidate.rs` sha256 `7e9dd3d7...` = SOURCE; `diff -r -q` against `ref/src`: only that file; against the iteration tree `cand-csp/src`: identical |
| binaries | `cand-csp-final/hole_replay-default` `98bdbd3f...`, `-jcc32` `803f37bc...` (ref `3decb677...`, `4b2c1cc5...`) |
| specification | `synth/INV1/spelling.md` 2/S1; `synth/C/scripts/spell_csp_replay.py`; climb check `synth/INV1/spelling--1--check.md` (its four obligations) |

## 1. Tier rule (L): holds

- `construct` (candidate.rs 388-394) is `Shipped::construct` plus two slot assignments (`len = 0`,
  `csp = false`), the slot reset `prog.reset()` performs. Nothing else is done before the timed suffix.
- `chase` (397-455) is `Program::capture` line for line (entry checks, `edited_length`, the second
  check, `record` with `segments.clear`, the tape resize, `chase_pages`, the restore of the anchor
  links, `segments.extend`, the three dictionary swaps, `len`), with `classify` (the ClassDict and `pi`)
  and the `pi` load added. I compared it against `out_tail_tour/program.rs:50-128` and
  `out_tail_tour.rs:967-1059, 1480-1724` statement by statement: the only differences are the batch
  store (`pi[...]` instead of `(x >> bits) as u16`), the stop search against `tape_stop`, `next_page`
  passed in, and the `pi.len()` check. `classify` and `identity` have one call site each, in `chase`
  (422, 428); no table, count, numbering or layout is computed in `construct`, in `Default` or outside
  the timer.
- State carried across blocks and rounds holds no free result: the 64 Ki-entry `pi` (allocated zeroed
  once in `Default`) is rewritten for every code each chase and its previous block's tail and stop entry
  are cleared in `Pi::begin` (timed); `CSlot`'s tables are resized and every entry rewritten each chase
  (LONG entries `0..nl`, the dummy `nl`, inline `nl+1..size`: a bijection, checked independently below);
  the tape is rewritten by the chase; `Batch` and the checkpoints are made per finish. With depth D the
  finish of a block uses only its own slot (tape, tables, `long`), never `pi`, so later chases cannot
  leak into it. Vector capacity reuse is the shipped pattern (`Program` and `Arena` do the same).
- `finish` reads nothing that the shipped finish does not get from its slot.

## 2. Exactness

### 2.1 Specification onto code

| specification (spelling.md S1, replay) | code (cand-csp-final candidate.rs) | checked |
|---|---|---|
| inline `i >= 0`, LONG `i = -1, -2, ...`, `pi(c) = 2i` as i16, stop odd | `classify` 318-374; dummy at `i = 0`, inline from 1 (deviation 1); `PI_STOP = 1` | numbering re-derived independently from the widths on every real block and every synthetic dictionary (`review.rs` `entries`): equal |
| slot' = inline word or LONG head, adv = true length, src = LONG start, base at index 0 | `cslot`/`adv`/`src` with base `nl` | every code's entry compared with the shipped word on all 1,234 real blocks: equal |
| validate LONG `src + adv` once; fall back above 65,535 B or 16,383 codes a class | 355-368, 334 (plus: width above 16, LONG of 16 B or less, no inline code, `inline16`/`lens` mismatch) | accept at 16,383 / 65,535, refuse at 16,384 / 65,536 and every invariant breach (review `class_limits`, 0 failures) |
| chase: `batch = pi[x >> BITS]` | 1339 (`& 0xFFFF`, the shipped `as u16` index), 1472; stop by `tape_stop` | `pi` is injective on reachable codes and the stop (inline even > 0, LONG even < 0, stop 1, absent codes 0), so the stop position, `taken`, pages and refusals equal the shipped chase's |
| pass 1: per code sign-extended load, adv load, 16 B slot store at `p`, `p += adv`; `cp` every 4 | `pass1` 817-895 (two groups an iteration) | |
| guard per group: group placed only if it ends `<= limit - 16` | `p4 > gend` 841, `gend = base + glim`, `glim = limit - 16` | the replay's exact form (deviation 2); same store bound |
| failed guard: pass 2 of the batch, then the shipped exact path | 672-682 then `exact = true`; `exact_codes` 718-733 | same bytes as the replay's retry rule (shown in deviation 3; the retry cannot succeed at the natural limit since `p` never decreases) |
| mask: sign of each tape value, 16 YMM loads, pack, permute, movemask | `long_mask_avx2` 932-952 (`packs_epi16` lanes `a0-7 b0-7 a8-15 b8-15`, `0xD8` restores code order) | portable `long_mask` is the scalar definition; both used in runs |
| mask cut at the processed prefix (check obligation 1) | `keep(placed, 64q)` 1019 | mutant 1 (mask uncut) segfaults on the first synthetic seed |
| pass 2 per batch of 4, before every fold, before the exact path (obligation 2) | 683, 675, 706; fold at 694 after the fill | mutant 4 (no fill before a mid-batch fold) fails 119,133 cases |
| LONG start = `cp[j>>2]` + earlier advances of its group | `fill` 1057-1077: one u64 group load masked below the code (masked codes read the dummy, advance 0), three adv loads | |
| copy: 17..64 B pieces at `min(16, L-16)`, `min(32, L-16)`, `L-16`; above, 64 B steps from 0 then `[L-64, L)` | `copy_hole` 1087-1126: `a = min(L,32)-16`, `b = min(L,48)-16`, `c = L-16` | the three pieces cover `[16, L)` for every `L` in 17..64 (head `[0,16)` from pass 1); mutant 3 (a off by one) fails 807,550 cases |

The written argument maps onto the code as follows. Spans are contiguous because `p` only advances by
true lengths (pass 1 and the exact path continue from the same `d`). Every pass-1 store of a later code
starts at or after the end of the current span (`adv >= 0`), so an inline span's last covering store is
its own slot store; the partial last group's absent codes are the dummy, whose stores land at the
group's end, inside the guard, and are overwritten by the next code or the exact path (mutant 5, stale
values instead of the dummy, fails 268,580 cases). A LONG span's head is its own store; pass 2 writes only
inside LONG spans, true bytes, after its batch's pass 1 and before the fold of the same page end, and no
later store reaches back into a filled span. At the block's end the guard sends at least the last 16
bytes to the exact path, so no overshoot survives and no store reaches past `limit` (mutant 2, guard one
byte loose, overruns the canary or the result in 1,329 cases). The CRC is folded over final bytes only.

### 2.2 Exactness runs, both layouts (reviewer's runs)

From `/home/user/mibz2`, one round (`L 1`, warm-up plus timed pass, three arms each), logs
`native/csp/review-logs/r-*.out` (command and binary sha256 at the top; the harness stops on any CRC,
length or hash mismatch). `$F` = `cand-csp-final`, `$R` = `ref`.

| run | command | result (default / jcc32) |
|---|---|---|
| ref x1 | `$R/hole_replay-$L corpora/wikidata.bz2 L 1` | bad 0, `7f50c5945f078952` / same |
| x1 | `CSP_STATS=1 $F/hole_replay-$L corpora/wikidata.bz2 L 1` | bad 0, `7f50c5945f078952` = ref / same; 466 CSP finishes, 0 shipped path, guard fails once a finish in the last tenth, exact tail 3,270 codes |
| x1 depth 1 | `$F/hole_replay-$L corpora/wikidata.bz2 L 1 --depth 1` | bad 0, `7f50c5945f078952` / same |
| ref held-out | `$R/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 1` | bad 0, `eb6d9a315322e51c` / same (1,001 blocks, 900,896,925 B) |
| held-out (whole) | `CSP_STATS=1 $F/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 1` | bad 0, `eb6d9a315322e51c` = ref / same; 2,002 CSP finishes |
| held-out every 4 | `$F/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 1 --every 4` | bad 0, `8c303b0732373310` / same |

### 2.3 Forced fallback modes (new seeds, not the implementer's)

All bad 0 with the reference hash of the corpus (`7f50...` x1, `eb6d...` held-out); `# csp-stats` in each log.

| log | hooks | paths taken |
|---|---|---|
| r-x1-L-default-guard11..13 | `CSP_FORCE_GUARD=11..13` | 49-60 exact from the start, 406-417 guard failures |
| r-x1-L-jcc32-guard14 | jcc32, `CSP_FORCE_GUARD=14` | 57 exact-start, 409 failures |
| r-x1-L-default-shipped2 | `CSP_FORCE_SHIPPED=2` | 233 whole-block shipped (tables built, then the identity `pi`), 233 CSP |
| r-x1-L-default-portable-generic-guard15 | portable + generic chase + guard 15 | 466 portable finishes, 55 exact-start, 411 failures |
| r-x1-L-jcc32-depth1-guard18-shipped4 | jcc32, depth 1, guard 18, shipped every 4th | 116 shipped, 36 exact-start, 314 failures |
| r-ho-L-default-guard16 | whole held-out, guard 16 | 261 exact-start, 1,741 failures |
| r-ho-L-jcc32-portable-guard17-shipped3 | whole held-out, jcc32, portable, guard 17, shipped every 3rd | 667 shipped, 1,335 portable, 170 exact-start, 1,165 failures |
| r-ho-L-default-generic | whole held-out, every block through the generic chase | 2,002 CSP |

## 3. Memory safety

I walked every `unsafe` block (63 occurrences) with my own bounds; none relies on an unchecked value:

- **Tables** (617): `nl + 2 <= cslot.len() == adv.len()`, `src.len() == nl`, checked at entry of
  `emit_csp`; base pointers keep the whole table's provenance, so negative offsets stay inside it.
- **Tape values are always table-valid**, independent of the links: at chase time every one of `pi`'s
  65,536 entries is a class code of this block's tables, 0 or `PI_STOP` (`classify` writes `0..codes`,
  `begin` zeroes the previous block's tail and stop; review `pi_states`, 400 random transitions between
  sizes, stops, identity and half-written refusals: 0 failures). A link code at or above the dictionary
  reads the dummy (the shipped speller would index out of bounds; unreachable from `construct`).
- **Reads beyond `count`** (stale tape): pass 1 reads code `j + 1`, `j + 2` of a partial group
  (`j <= 252`, inside the 512 B page) and replaces them by the dummy; the mask reads the whole page and
  is cut by `keep`; `fill`'s group load is masked below the LONG code. Synthetic stale content (random,
  other codes' class values, `0x8000`, `0x7FFF`, `PI_STOP`) never reached a table index or an output store.
- **Stores**: pass 1 stores only for groups ending `<= gend`, so every 16 B store ends `<= limit`; the
  addresses beyond are formed with `wrapping_add` and only compared; `offset_from` and `add` are taken
  only on in-bounds results. `fill` writes `[p, p + L)` inside a placed group; `copy_hole`'s pieces lie in
  `[0, L)` of both words. Canaries of 4 KiB on both sides of every synthetic and real-block output:
  never touched (mutant 2's failures include canary hits: a one-byte overrun is caught).
- **Aliasing**: `base` is derived once from `dst`; the exact path's `from_raw_parts_mut(base, limit)` is
  used only while no pointer derived from `base` is live, and `dst` is not used again.
- **AVX2**: `emit_csp::<true>`, `pass1_avx2`, `pass2_avx2` are reached only when `Kernels::detect` set
  `avx2`; `long_mask_avx2` and `copy_hole::<true>` are inlined only into AVX2 bodies; the portable
  instantiation has the AVX2 arms const-dead.
- **Chase**: the `pi` reads are `< 1 << 16` by construction (`x >> 17`, `x >> 18`, `& 0xFFFF`); the link
  reads keep the shipped precondition.
- **Malformed input**: the chase refuses exactly where the shipped one does (same checks; the stop
  position and `taken` are identical, 2.1). In the finish, for every synthetic program the declared
  length was also set to true length -17, -16, -15, -1, +1, +15, +16, +17: CSP (both bodies) and the
  shipped speller on the same tour both return `None`, with the canaries intact (8 x 2 cases a program).
  For a well-formed tour both return the same CRC (the guard can only move bytes to the exact path).
  The only divergences are unreachable internal states: a page count above 256 (CSP refuses; the shipped
  speller would read into the next page), and out-of-range codes (dummy vs out-of-bounds).

## 4. Counterexample search (reviewer's test mode)

A separate test mode in a copy of the tree, `/home/user/scratch/pic/kernel/cand-csp-review`: the body
unchanged plus `native/csp/review/review.rs` (sha256 `923254bd...`) and four hooks and five mutant
switches in `candidate.rs` (`native/csp/review/candidate-hooks.diff`, sha256 `1be42dd7...`; the
switches read one relaxed atomic that is 0 unless `CSP_REVIEW_MUTANT` is set). It calls the body's own
`classify`, `emit_csp_avx2`, `emit_csp_portable`, `Hole::finish` and `emit_shipped`; the reference is
always independent (concatenated words; on real blocks the shipped dictionary along the tour and the
stored CRC).

**Synthetic programs** (`CSP_REVIEW_SYNTH=SEED[:SCALE]`): shuffled page ids, spare pages, stale page
tails, random or zero `inline16` padding, junk between LONG words; each program checked at the natural
guard, at every guard position 0-40 (dense programs 0-160) bytes below the tight end, around tile
folds, at 0, at 8 random positions and on the exact path from the start, both bodies, plus `Hole::finish`
and the shipped speller on the identity tape, plus the 8 malformed lengths:

| family | what it attacks | seed 1 (default) | seed 3 x2 (default, jcc32) |
|---|---|---|---|
| mixed | corpus-like mix, words to 4,097 B, up to 8 segments | 300 programs, 56,600 cases, 0 failures | 600, 109,224, 0 / 0 |
| dense-long | 95% LONG codes at the piece boundaries (17-96 B) | 200, 31,390, 0 | 400, 61,691, 0 / 0 |
| zero-heavy | 60% zero-length codes, runs at segment and block ends | 200, 26,056, 0 | 400, 53,287, 0 / 0 |
| tiny | 1-12 segments of 1-6 codes: partial groups of every size, blocks under, at and just over 16 B | 3,000, 828,788, 0 | 6,000, 1,648,370, 0 / 0 |
| size-limit | words of 60,000-65,535 B, tiles crossed inside a word | 12, 2,998, 0 | 24, 6,120, 0 / 0 |
| boundary-groups | 4-groups over lengths 0, 1, 15, 16, 17, 31-33, 47-49, 63-65, 127-129 | 300, 126,362, 0 | 600, 248,166, 0 / 0 |
| class limits | 16,383 LONG + 16,383 inline codes (tape values +-32,766), tours on both extremes; accept/refuse at every bound | 582 cases, 0 | 558, 0 / 0 |
| `pi` states | 400 transitions (sizes 256-30,256, stops 4,095-65,535, identity, refusals after `pi` was written) | 400, 0 | 400, 0 / 0 |
| total | | **1,073,176 cases, 0 failures** | **2,127,816 / 2,127,816, 0 / 0** |

**Real blocks** (`CSP_REVIEW_REAL=N`, inside the body's `finish`): for each CSP finish, (a) the class
numbering and every table entry re-derived from the shipped dictionary, (b) the reference spelling along
the real tour (equal to the output and the stored CRC), (c) a guard sweep (every position 0-40 below the
tight end, around the first, last and two middle folds, random, exact from the start; three quarters
AVX2), (d) four mutated dictionaries on the real tour, tape remapped through a fresh `classify`:
30% zero-length codes; 20% LONG at boundary lengths; every code but literal 0 LONG at 17-33 B (dense
LONG groups everywhere); up to four 65,521-65,535 B words on codes visited 1-3 times. Each mutated block
checked at the tight end (25 positions), a random guard and the exact path, both bodies.

| log | corpus | blocks checked | mutated programs | cases | failures |
|---|---|---:|---|---:|---:|
| v-real-x1-default | x1 | 233 | 932 (1,607,198,505 B) | 49,163 | 0 |
| v-real-x1-jcc32 | x1, jcc32 | 233 | 932 (1,607,198,505 B) | 49,163 | 0 |
| v-real-ho-default | held-out, all 1,001 | 1,001 | 4,004 (10,211,927,393 B) | 211,211 | 0 |

**The test has teeth** (`v-mutants-seed2-default.out`, seed 2): mutant 0 (none) 1,061,146 cases, 0
failures; 1 (mask not cut at the placed prefix, the check's naive variant) SIGSEGV; 2 (guard one byte
loose) 1,329 failures; 3 (first fill piece one byte late) 807,550; 4 (no fill before a mid-batch fold)
119,133; 5 (stale value instead of the dummy in the partial group) 268,580.

## 5. Build discipline

- **Provenance of the binaries.** A rebuild of `cand-csp-final` in both layouts (4.3 commands; cargo
  recompiled it from that tree, 26 s and 29 s) reproduced `98bdbd3f...` and `803f37bc...` byte for byte,
  so the binaries used in every run above are the pinned patch's body. Only the hole_replay example was
  built, release, incrementally, in the per-layout target directories under their locks; no check,
  clippy, fmt, test, Miri or CI.
- **No free intermediates in the body** (section 1): nothing survives a block but buffer capacity and
  `pi`'s storage, both rewritten in the timed chase.
- **H1 (process hazard, not in this body): a tree built after another into the same target directory
  can silently get the other tree's binary.** Cargo's dep-info stores source paths relative to the
  package root (`.fingerprint/mibz2-594a5e7f25bdfddd/dep-lib-mibz2` lists `src/open/hole_replay/candidate.rs`),
  and two copies of the workspace share one artifact name, so a tree whose files are all older than the
  other tree's last compile is judged fresh. Minimal repro (seen here): build `cand-csp-final` jcc32
  (compiles at 20:22:45); then build `cand-csp-review` jcc32, whose sources were edited at 20:18:49:
  no compile, and the copied binary is `803f37bc...`, the final tree's, not the review tree's. After
  `touch src/open/hole_replay/candidate.rs` it compiled (`9e2593f3...`). Under 4.3's loop (both trees
  staged first, then ref built, then cand) the cand build can therefore come out as the ref binary, and a
  screen would time shipped against shipped without any exactness signal. It did not happen to this
  body (its binaries differ from ref's, print CSP path counts, and reproduce from their own tree).
  Guard for the timing session: `touch` the tree's `src` before each build, require cargo's
  `Compiling mibz2 ... (TREE)` line, and check that the cand binary's sha256 differs from ref's.

## 6. Issues

| # | severity | issue | repro | effect on verdict |
|---|---|---|---|---|
| H1 | process (harness 4.3) | shared target directory reuses another tree's artifacts when this tree's sources are older | section 5 | none for this body; guard the timing session's builds |
| N1 | note | `pi` is a 128 KiB table, not the check's suggested 4 KB remap of the sentinel; a block touches its codes' entries (about 8 KB) and one stop line | read `Pi` 163-184 | performance only (L1/L2 footprint in the chase), exact either way |
| N2 | note | test hooks and counters sit in the timed paths: an `Option` test per finish, about ten integer updates and one division a block | candidate.rs 469-490, 141-157 | negligible; a production port would drop them (B5 review of the unsafe blocks as BUILD.md lists) |
| N3 | note | unreachable divergences from the shipped speller on impossible slot states (page count above 256, link codes outside the dictionary): CSP refuses or reads the dummy where the shipped code would over-read | section 3 | none (neither state can come from `construct` and `chase`) |

The implementer's deviations 1-11 were each checked against the code and the runs above; all hold as
stated.

## 7. Reproduction

```
P=research/explorations/paid-inversion-climb; K=/home/user/scratch/pic/kernel
# exactness (section 2): the r-* logs; e.g.
for L in default jcc32; do
  CSP_STATS=1 $K/cand-csp-final/hole_replay-$L corpora/wikidata.bz2 L 1
  $K/cand-csp-final/hole_replay-$L corpora/wikidata.bz2 L 1 --depth 1
  CSP_STATS=1 $K/cand-csp-final/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 1
  $K/cand-csp-final/hole_replay-$L corpora/pic-distinct-heldout.bz2 L 1 --every 4
done
CSP_STATS=1 CSP_FORCE_PORTABLE=1 CSP_FORCE_GUARD=17 CSP_FORCE_SHIPPED=3 $K/cand-csp-final/hole_replay-jcc32 corpora/pic-distinct-heldout.bz2 L 1
# test mode (section 4): a copy of the clean tree plus the review files (V = any new directory;
# the reviewer's copy is $K/cand-csp-review)
V=$K/cand-csp-review2
python3 $P/harness/stage.py 10ffe9de12b672823eb9a4553def8b89d1656371 $V \
  $P/map/harness-kit/kernel_patch.py $P/native/csp/cand_kernel.py
mkdir -p $V/src/open/hole_replay/candidate
cp $P/native/csp/review/review.rs $V/src/open/hole_replay/candidate/
patch -p1 -d $V < $P/native/csp/review/candidate-hooks.diff
touch $V/src/open/hole_replay/candidate.rs $V/src/open/hole_replay/candidate/review.rs   # H1
# build as map/harness.md 4.3 (copy the binary to $V/hole_replay-mutants-$L), then:
CSP_REVIEW_SYNTH=1 $V/hole_replay-mutants-default corpora/wikidata.bz2 L 1
CSP_REVIEW_SYNTH=3:2 $V/hole_replay-mutants-jcc32 corpora/wikidata.bz2 L 1
CSP_REVIEW_REAL=233 $V/hole_replay-mutants-default corpora/wikidata.bz2 L 1
CSP_REVIEW_REAL=1001 $V/hole_replay-mutants-default corpora/pic-distinct-heldout.bz2 L 1
for m in 1 2 3 4 5; do CSP_REVIEW_MUTANT=$m CSP_REVIEW_SYNTH=2 $V/hole_replay-mutants-default corpora/wikidata.bz2 L 1; done
```

Review binaries: `hole_replay-mutants-default` `d0f13f3e...`, `hole_replay-mutants-jcc32` `9e2593f3...`;
the held-out real run used `hole_replay-review` `3f30ea15...`, the same test mode before the mutant
switches were added (its x1 counts equal the switch build's: 49,163 cases).
