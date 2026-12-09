# Pricing a run-record wavefront builder for the census-chosen interval cut

- **Investigation:** `grothendieckian-synthesis--interval-cut-wavefront-builder`
- **Mechanism:** `run-record-wavefront-builder-arm`
- **Idea claim taken up:** `interval-cut-wavefront-builder` (the handoff of `research/synthesis/clock-fibre-wavefront/`, frozen verdict STREAMS for `fixed:GF:1:4`).
- **Base:** `origin/master` `40fdff23fd` (8 December 2026).
- **Draws on (provenance only):** `research/synthesis/clock-fibre-wavefront/` (fibre-order lemma, census), `research/synthesis/interval-cut-residual-builder/` (harness, reference builder, F1, frozen screen), `research/synthesis/fused-interval-cut/` (STOP at ρ = 2.9; exchange rate about 2 ns per removed step).

---

## Frozen registration (written before any wavefront builder code was timed)

### 1. Question

The walked builder F1 (`interval-cut-residual-builder`) produced the byte-identical residual table of `fixed:GF:1:4` but cost 6.51 × (C + g) on this host, about 70 ns per strip visit, and the fused form cost 2.9 × Open (`fused-interval-cut`). The clock-fibre census proved that the level-1 strips over $I = [gf_1, gf_4)$ can instead be acquired floor by floor, in row order, by a stable partition by letter along LF, and measured the floors as dense (0.225 fresh run-record lines per piece, 6.7M pieces held-out).

**Can a builder whose level-1 induction is that wavefront, over the run records, produce the byte-identical residual table within the claim's budget on this host?**

### 2. What is built and what is charged

The arm **W** (`wave`) is a `construction::set_substitute` builder, called exactly like F1, that returns the residual table. Everything from the capped run records to the returned `Substitute` is inside its timer:

- the maximal runs, histogram and per-run LF bases;
- **level 1 by wavefront:** floor 0 is the LF image of $I$ by letter, cut at $lo$ and $hi$; each floor is split at run boundaries, its sub-pieces stably partitioned by letter into the next floor (no merge, sort or gather of rows), cut at $lo$ and $hi$, and the pieces inside $I$ leave as groups;
- the groups' **spellings** (the return words, $S$ + groups bytes), from a piece tree or any other exact means;
- ordering the groups into the reference's token order;
- the residual $D$ (tokens and $LF_D$ on $I$'s rows), and **Open's construction on $D$** (level 2: kept rows = $D$-runs of width ≤ 16 plus the mark, their path words, the dictionary, the mark split), by any exact means;
- per-pass setup and all scratch management.

Scratch buffers may be reused across blocks in a worker thread (as F1 does). Nothing is precomputed across blocks. `unsafe` stays forbidden in the harness.

### 3. Exactness gate

A `verify` run on all 233 Open-route blocks: W must return a `Substitute` equal field by field (`m`, `mark`, `bits`, `edges`, `spelling`, `inline16`, `lens`) to the reference (`reference.rs`, #2616's builder, verbatim) on every block, including blocks the reference declines. Any mismatch voids that variant. Every timed pass also checks the decoder's output SHA-256. The wavefront's level-1 groups were already shown equal to `cut_census.cpp::induce` on every block (clock-fibre C2); this gate checks the whole table.

### 4. Measurement and decision rule (frozen; identical to `interval-cut-residual-builder` §4)

- This 4-vCPU development host, pinned `wikidata.bz2` (SHA-256 `82f65ace…9915`, output `3f075e30…cdaf`), 8 requested threads (at 1, 2 or 4 threads no block takes the Open route here), release build with fat LTO, `Mode::Record`.
- Five processes per arm, three Record passes each, arms alternating with `none`. Per pass, $B$ is the builder's mean per built block and $C$ is Open's mean construction per admitted block in the same pass. A process's value is its median pass ratio $r = B / (C + g)$, $g$ = 53 µs (#2616's development figure).
- **FIT** if the median $r$ over five processes is ≤ 1.00: one cooperative i9 recipe for the builder arm against 812.1 µs per block (C0 + g there) is licensed, reporting more than one concurrency (`docs/journal/2026-12-08-harnessing-the-convergence.md`).
- **STOP** if the median $r$ > 1.25 (the claim's stop test). Recorded as a scoped dead-end; no i9 time.
- **MARGINAL** in between: the i9 recipe is licensed only with the builder arm in it.
- At most **three** W variants enter the screen; the lowest median $r$ decides, each under the same fixed thresholds. Development iteration uses a single-threaded replay of the blocks' run records (`bench` arm) and is exploratory: it decides nothing and is reported only as attribution.

### 5. Diagnostics (reported, not decisive)

Per block: runs, pieces $W$, sub-pieces (appends), passes, groups, spelling bytes, $D$ segments, level-2 work, $m$; and the single-threaded replay's per-phase time (runs, level 1, spelling, $D$, level 2 and dictionary), set beside the per-piece bar of about 10.8 ns (i9) from the claim.

### 6. Budget

One session (about five active hours on this host). No workstation time without a separate cooperative registration. No production path change: the harness is a separate crate on the `ideal-construction` feature.

---

<!-- RESULTS BELOW -->

## Results

Reproduce: `bash ../../../bench/corpus.sh` (from the repository root) for `corpora/wikidata.bz2`, then in `harness/` `cargo build --release`, `bash screen.sh wave CORPUS ../data/screen-dev.jsonl`, `bash screen.sh wave2 CORPUS ../data/screen-dev-w2.jsonl` and `python3 score.py FILE`. Pins and host are in `data/env.txt`.

**Order of work, disclosed.** The registration was pushed at `556ea67e36` before any builder code. W1 was written and checked for exactness, then iterated on the single-threaded replay (`bench` arm), which is exploratory. Before the W1 screen, two smoke passes of W1 and F1 and six passes of the level-1-only diagnostic ran in the screen cell. Between the W1 screen and the W2 screen, the owner journal's consolidated design (`docs/journal/2026-12-08-level-one-builder-candidate.md`, #2874, merged after this registration's base) was read. W2 implements its stages 1, 2 and a variant of 4. Its stage 3 (birth-depth spelling) is measured below as a census but not built; the reason is given there.

### Exactness

Both variants are exact. In-process `verify-wave` and `verify-wave2` runs on all 233 Open-route blocks gave **0 mismatches**, field by field against #2616's reference (`data/verify.jsonl`; 232 substituted, and the one block the reference declines W1 and W2 decline too). Every timed pass reproduced the output SHA-256. The replay check (`bench … check`, `check2`) agrees on the dumped run records, including the unsorted ablation below.

- **W1** (`harness/src/wave.rs`). Level 1 is the clock-fibre wavefront. Each floor is cut at $lo$ and $hi$; the pieces inside leave as groups. Exterior pieces find their run by a rank bitvector over run starts, branch-free. They are split at run boundaries and mapped by LF, and the sub-pieces are stably partitioned by letter into the next floor. Spellings come from a piece tree (parent and letter packed in one word), read by eight interleaved chases. Groups are put in token order by a three-pass LSD radix sort on first target. From $D$ on, W1 is F1's construction: segments, kept ranks, the walked level 2 and the dictionary, with F1's sampled row index replaced by rank.
- **W2** (`harness/src/wave2.rs`). W2 is W1 with **level 2 as a second wavefront** over $D$'s segments. Every chain of a token's kept rows is a floor-0 piece. Pieces split at strip and kept-run boundaries (rank over segment starts). Landings leave as chunks, carrying their element offset. Chunks are taken in element order, which is exactly the reference's code-assignment order. Path words come from a level-2 node tree. No chunk waits on another's width.

### Frozen screen (section 4; `data/screen-dev*.jsonl`, `data/screen-dev*-score.txt`)

| arm | median $r = B/(C+g)$, 5 processes | per-process range | builder $B$ per block | Open's $C$, same passes |
|---|---:|---:|---:|---:|
| **W1** (`wave`) | **6.93** | 6.68–7.56 | 11.68 ms | 1.66 ms |
| W2 (`wave2`) | 7.74 | 7.05–7.97 | 10.95 ms | 1.35 ms |

**Verdict: STOP.** The lowest median, W1's 6.93, is far above the 1.25 threshold, and so is every process of both variants. W2's builder is faster than W1's in the same cell, but its passes drew a lower $C$, so its ratio is higher. In this oversubscribed cell (8 threads on 4 vCPUs) the two are indistinguishable. No i9 recipe is registered, and no third variant was tried (see "Why no rescue").

**Context in the same cell and session** (diagnostics, `data/diag-dev*`; not decisive):

| arm | median $r$ (2 processes) | $B$ per block |
|---|---:|---:|
| F1 (`fast`, the walked builder #2664 screened at 6.51) | 7.34 | 12.12 ms |
| **W1, level 1 and spellings only** (`wave-l1`: returns before $D$) | **3.96** | 4.99 ms |

The cell has drifted up since #2664's screen, and the wavefront builder is **no faster than the walked builder** it was to replace. **Level 1 alone, before $D$ exists, is 3.2× the STOP line.**

### Where the time goes (exploratory single-threaded replay; `data/bench-single*.txt`)

Medians of three replays of the 233 blocks' run records on one core, µs per block (host noise about ±15%). Per block: 56,585 pieces, 70,046 sub-pieces, 127.9 passes, 13,536 groups; 19,452 $D$ segments, 32,269 kept rows, 13,419 level-2 chunks over 43–44k level-2 strip visits, and 183,766 bytes of long dictionary words.

| phase | W1 | W2 | per item (W2) |
|---|---:|---:|---|
| maximal runs and LF bases | 294 | 252 | 3.6 ns per record |
| rank bitvector and run-record array | 213 | 188 | |
| level 1: cut, run lookup, split | 1,150 | 1,002 | 17.7 ns per piece |
| level 1: stable partition by letter | 309 | 266 | 3.8 ns per sub-piece |
| spellings and token order | 564 | 497 | 5.6 ns per spelled byte |
| $D$: segments, kept ranks, ends | 401 | 358 | |
| level 2 and dictionary (Open's construction on $D$) | 2,144 | 1,672 | 125 ns per chunk |
| **total** | **5,101** | **4,283** | |
| F1, same replay | 4,858 | | |

On the same host, Open's whole construction is about 0.73 ms per block (the minimum of five passes with all decoder threads pinned to one CPU; `data/open-one-cpu.jsonl`). On one core, then:

- level 1 with its spellings (1.77 ms in W2) is about 2.4× Open's whole construction;
- level 2 with the dictionary (1.67 ms) is about 2.3×.

The claim's per-piece bar is about 10.8 ns on the i9. This host's equivalent is lower still: 1.25 × (C + g) for everything comes to about 0.98 ms on one core. Against that, W2's level-1 core alone runs at 22 ns per piece (cut, lookup, split and partition) and 31 ns with spellings.

**Ablation: the fibre order does not pay for its partition here.** The wavefront is exact without the stable partition: the floors are left unsorted, and run lookup by rank does not need order (`WAVE_UNSORTED`, replay only). The total did not get worse (4,788 µs against W1's 5,101, inside the noise). The partition's 0.27–0.31 ms bought at most about 0.1 ms in the split pass.

At block scale the run records (about 65k runs, 520 KB, plus a 225 KB rank directory) sit in this host's 2 MB L2. The census's "jumps" are mostly L2 hits, not the memory misses its paper estimate priced at one Open visit each. What binds is instruction work per piece: about a dozen loads and stores, a rank lookup and a data-dependent split per piece, in passes that are bandwidth-light. Several decoders contending for L2 and L3, the regime the consolidated design flags, was not tested; it could favour the sorted order.

### Birth-depth census (untimed; `data/birth-depth-census.tsv`, `data/birth-depth-summary.txt`)

The consolidated design names the payload distribution of birth-depth spelling (its stage 3) as the one unmeasured structural quantity, so the replay measured it on all 233 blocks. The lowest-origin child of each piece, cut part or run-split sub-piece, inherits its parent's history. Every other child is born with the whole current history. A group's payload δ is its history length minus its birth length.

- **Identity checked.** Σδ = sub-pieces + roots exactly (16,338,056 = 16,320,618 + 17,438).
- **Distribution.** Mean δ = 5.18 letters, E[δ²] = 70.0, maximum 227. Of all groups, 86.3% have δ ≤ 8, 97.2% ≤ 16 and 99.0% ≤ 32.
- **Overflow chunks.** 2,869 per block at K = 8 and 634 at K = 16.
- **Peak floor.** Median 10,241 pieces per block, maximum 29,339 (one floor of one block). The mean of about 550 per floor hides this. At 16 to 20 bytes a record, the peak floors are 160 to 590 KB: L2-scale, not L1. This confirms the 12:58Z residency correction.

Birth-depth spelling would replace the 0.50 ms spellings phase, about 12% of W2. Removing that phase entirely would leave W2 at about $r$ ≈ 6.8 pro rata, so it was not built here.

### Why no rescue is pursued

Even the STOP line needs W2's single-core total to fall from 4.3 ms to about 0.98 ms. Two things would both have to happen:

- level 1, which is cut, lookup, split, partition and spellings at about 1.77 ms today (31 ns per piece), would need about a 5× reduction;
- level 2 and the dictionary would have to approach Open's own per-edge rate.

On the second point, the claim's budget assumed Open's construction on $D$ costs Open's per-edge rate (about 185 µs per block on the i9). The residual table spells every level-2 word in full, as a concatenation of level-1 words: 13.4k chunks and about 184 KB of long words per block. Neither a walk (F1) nor a wavefront (W2) produces it at that rate on this host; both take 1.7–2.1 ms on one core. Neither condition has a credible lever here: the per-piece work is already branch-light and cache-resident. Under the protocol's own rule (a later variant only within reach of the budget), the investigation stops.

### Scope of the STOP

- **Covered:** `fixed:GF:1:4`; the residual table byte-identical to #2616's format (level 2 = kept $D$-runs of width ≤ 16 plus the mark, full-spelled dictionary); this development host and its oversubscribed 8-thread cell.
- **Not covered:**
  - other cuts;
  - other table formats, for instance level-2 words referring into the level-1 pool rather than spelled. That would change the consumer and need a new consumer test;
  - the i9;
  - several concurrent decoders.
- **Unaffected:** the consolidated design's prior question, κ in the fully real pool measured with prebuilt tables (decoder-composition). This result says that on this host the builder cannot pay for the consumer saving at any κ, because builder plus $D$ costs several times $C_0$.

No decoder, queue, workstation or `src/` change was made.
