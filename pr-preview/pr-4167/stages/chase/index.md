# 6\. The tour's chase

To undo bzip2's sort, a decoder has to visit the rows of the sorted block in the order of the text. mibz2 shortens that walk first: it keeps about one row in eight of a typical Wikidata block and stores, for each kept row, the next one to visit and the word to write on the way. Once [wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/wiring/index.md>) has laid this compressed permutation \\(\\Psi\_m\\) out as the `4 B × m` links array, the decoder must traverse it in cycle order to learn the exact sequence of return-word codes that spell the block. This stage—the tour's chase—is where memory-level parallelism lives inside Open. Just as mibz2's general-purpose fallback runs [32 couriers in parallel](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/concepts/couriers/index.md>) over the full T-vector, Open's chase plants anchor flags across the retained rows and runs interleaved pointer-chasing lanes in lockstep (twelve on almost every Wikidata block since v0.5.35, eight otherwise), recording each step's 16-bit word code into compact tour pages for [spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/spelling/index.md>).

| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
| --- | --- |
| **Abstract count** | `m` — 26,567,581 total (mean 114,024/block, CV 0.288) |
| **Fitted unit price** | i9 2.69 (1T) / 3.09 (10T) ns/row (\\(R^2=0.973\\)) |
| **i9 cycle share (1T)** | **12.6%** (759.2 M cycles, 0.905 cyc/B, IPC 1.21) |
| **i9 cycle share (10T stream / direct)** | **14.2%** / **11.5%** |
| **i9 Top-Down L1 (1T default)** | Ret 40.1% · BadSpec 3.8% · FE 1.0% · BE 55.1% |
| **i9 planner headroom** | **78.6 ms** 1T (1.25→0.51 ns/row) / **48.6 ms** 10T CPU (1.39→0.93 ns/row; [\#3759](<https://github.com/lmmx/mibz2/pull/3759>)) |
| **Atlas role** | **Consumer** |

The times and counters in this table were measured on v0.5.33-era builds, whose chase ran eight lanes on every block. This page has no such figures for the 12-lane kernel yet.

## What the stage does

### The tour, and the two jobs it is split into

[Induction](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/induction/index.md>) has already dealt with most of the block. Of the \\(n\\) rows of the sorted block it keeps \\(m\\), and it gives each kept row a **return word**: the bytes that the ordinary row-by-row walk would write after leaving that row and before reaching a kept row again. [Wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/wiring/index.md>) then stores one 4-byte link per kept row. The low bits of `links[row]` hold the next kept row, and the high bits hold a code, which is the number of the return word to write on the way there.

Following those links from the row that opens the text, until every kept row has been visited once, is the **tour**. It is one cycle of \\(m\\) hops, and the words met along it, in order, are the decoded block. mibz2 divides the work into two passes:

- **Chasing**, this stage, follows the links and records only the codes, two bytes each. Every hop needs the row number that the hop before it loaded, so this is the part that waits for memory.
- **[Spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/spelling/index.md>)**, the next stage, reads the recorded codes in order and copies out the words. It has the whole sequence in front of it, so no copy waits for a link.

This page follows one real block throughout: block 1 of the Wikidata corpus, the one in [chapter 13 of the film](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/concepts/film/#wikidata>). It has 899,931 rows. Induction joins ribbons of rows 11,215 times and leaves 89,874 kept rows, so the tour takes 89,874 hops where the ordinary walk takes 899,931 steps, and its links fill 351 KiB where a table for every row would fill 3.6 MB.

### One tour cut into 96 segments

A walk can start at any kept row, but where it will be in the text is not known until the tour is complete. The chase therefore starts in many places and sorts out their order afterwards. `Arena::chase_pages` picks \\(N = 96\\) **anchors**, evenly spaced by row number from the row `root` at which the text opens:

\\\[ a\_i = \\Bigl(\\mathrm{root} + \\Bigl\\lfloor \\frac{i\\,m}{96} \\Bigr\\rfloor\\Bigr) \\bmod m, \\qquad 0 \\le i \< 96. \\\]

In the example `root` is row 35,272, and the next anchors are rows 36,208, 37,144 and 38,080. Segment \\(i\\) is the stretch of the tour from \\(a\_i\\) up to the next anchor that the walk meets, whichever that is. Together the 96 segments cover the cycle exactly once.

Even spacing in row numbers is not even spacing along the tour, because neighbouring rows can be far apart in the text. The segments of the example average 936 hops, but the shortest has 3 and the longest 4,557.

To mark an anchor, the chase saves its link and puts a **sentinel** in its place: a link that points back at the anchor itself and carries the reserved code `stop`, which no word uses (32,767 when a row index takes 17 bits, 16,383 when it takes 18). The saved links are put back before the stage returns.

### How a lane finishes, and what it does next

Each segment is walked by a **lane**, whose whole state is the link it loaded last. A lane starts from an anchor's saved link, and a hop does three things: it stores the code half of the link, isolates the row half, and loads the link at that row.

The lanes take turns, one hop each, for a **quantum** of 32 hops. Only then does the kernel look at how they fared. The 32 codes of each lane go to the end of its segment's list of **tour pages**, which hold 256 codes each, and a lane that has loaded a sentinel is finished. The sentinel's row number says which anchor it ran into, and hence which segment follows this one, and that is noted in `follower`. The lane is then given the next unwalked segment, in order of number, until all 96 have been handed out.

Testing once per quantum keeps the inner loop free of branches that depend on the data. The price is that a finished lane keeps hopping until the quantum ends, as does a lane for which no segment is left. It does no harm, since the sentinel leads back to itself and the surplus codes are dropped, but the turns are spent. For the example, the assignment rule gives 309 rounds of twelve lanes, or 118,656 turns for 89,874 hops.

Twelve lanes walk the film's block: 89,874 hops in 96 segments

Every bar is one segment, and the four longest are numbered in both pictures. The hop counts and the order are the block's own (`research/explainer-film/fixtures/block.json`). The lanes and rounds are replayed from the kernel's assignment rule, and are not a timing.

### Recovering the order of the segments

When the last segment closes, `follower[i]` names the segment that comes after segment \\(i\\) in the text. `trace_cycle` starts at segment 0, which begins at `root` and so opens the text, and reads the order off by following `follower` 96 times. In the example it begins 0, 79, 74, 61, 33, 30. The pages are not moved. Each segment keeps its first page, its last page and the number of codes in the last, and spelling visits the segments in the order traced.

The same step guards against a permutation that is not a single cycle, as a periodic or damaged block can produce. The stage succeeds only if the lanes recorded exactly \\(m\\) codes and the trace passes through all 96 segments once and ends where it began. Otherwise it reports nothing, and the block goes to an older walk that handles several cycles.

### Why take turns on one thread?

A lone walk can't be hurried. The address of each load is inside the result of the one before it, so a core that could have many loads in flight has only one, and spends most of its time waiting for it. The links of the example, at 351 KiB, don't fit in the 256 KiB L2 cache of the Core i9-10900K used for the measurements below, so some of those waits reach the shared L3.

Hops in *different* segments don't depend on one another. When one thread interleaves twelve lanes, the core meets twelve independent loads in a row, and its out-of-order engine starts them all without waiting for the first. By the time the thread returns to a lane, that lane's link has arrived or is well on its way. This is **memory-level parallelism**: each load takes as long as it did, but the waits overlap. No second thread is involved, and in a parallel decode every worker does this on its own block.

Counting the hops that must happen one after another shows what there is to gain. A single walk of the example is a chain of 89,874 loads. Twelve lanes finish in 309 rounds of 32, so the longest chain is 9,888. With eight lanes it would be 426 rounds, or 13,632. These are counts of dependent hops and not times: a core also needs cycles to issue each hop, which becomes the limit once the waits are hidden.

### Twelve lanes or eight

The number of lanes is chosen block by block, from the number of bits a row index needs, which is the smallest \\(b\\) with \\(m \\le 2^b\\):

| Row index | Kept rows | Kernel | Lanes |
| --- | --- | --- | ---: |
| 17 or 18 bits | 65,537 to 262,144 | `run_out_u16_const_bits::<17, 12>` or `::<18, 12>` | 12 |
| any other width | up to 65,536, or more than 262,144 | `run_out_u16_v2_fast` | 8 |

The 12-lane kernel has been the default since v0.5.35, and it takes 232 of the 233 Open blocks of the Wikidata corpus (99.6%). The example needs 17 bits. In v0.5.33 and v0.5.34 the 8-lane kernel chased every block that reached this stage, and a build without the Cargo feature `chase-wide-const-bits`, which `worker-kernel-stack` turns on by default, still does that. Both kernels cut the tour at the same 96 anchors and record the same codes in the same order.

What limits the number of lanes is registers. An x86-64 core has sixteen general-purpose registers, one of which is the stack pointer. A lane's state must stay in a register through the inner loop: if it spills to the stack, every hop pays an extra store and load. The 8-lane kernel takes the index width as a run-time value, so besides its eight lane states it holds the shift count (twice, because a variable `shr` takes its count in `cl`) and the mask. The 12-lane kernel is compiled once for 17 bits and once for 18, so shift and mask are constants inside the instructions. That releases three registers, and one more was unused. The compiled loop then has a use for all fifteen: twelve lane states, the address of `links`, the position in the quantum, and one scratch register. A hop is five instructions, with no spill:

```asm
movl  %ebx, %ebp              # copy the lane's link
shrl  $17, %ebp               # its code half
movw  %bp, 1192(%rsp,%r12)    # store the code in the lane's batch
andl  $131071, %ebx           # its row half
movl  (%r13,%rbx,4), %ebx     # load the next link
```

The immediate shift is also cheaper on these cores, one micro-operation where the shift by `cl` takes three. Twelve suits the memory system as well. A Skylake or Comet Lake core has twelve line fill buffers, the entries that track L1 misses in flight, so twelve lanes can keep every one of them busy and further lanes would have to queue. It also divides the 96 segments evenly.

### What spelling receives

The stage hands over the tour pages, the first and last page of each segment, and the order of the segments. [Spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/spelling/index.md>) reads the codes in that order and looks each one up in two small tables. In the example:

| Word | Codes | Share of hops | Bytes written | Share of bytes |
| --- | ---: | ---: | ---: | ---: |
| one letter | 74,596 | 83.0% | 74,596 | 8.3% |
| 2 to 16 bytes | 8,516 | 9.5% | 48,290 | 5.4% |
| 17 bytes or more | 6,762 | 7.5% | 777,045 | 86.3% |
| **total** | **89,874** |  | **899,931** |  |

The first hop leaves row 35,272 with the code of an 89-byte word that begins `412157,"id":"Q5412157"},"type":"wikibase`, and arrives at row 89,397, whose own word has 60 bytes. The chase saw two codes of two bytes each.

Where the pages live depends on the call. In most routes `phase1_setup` puts them at the far end of the block's own output buffer, which spelling fills from the front. `decode_parallel` writes them to a separate buffer (`Program::record`), because a block there is spelled later, once its place in the contiguous result is known. The block's exact length after run-length expansion, which fixes that place, is found just before the chase: `interval_rle::edited_length` works it out from the return words and the bands of rows that carry them.

**Why the chase grows faster than linearly in \\(m\\).** Across the 233 Open Wikidata blocks, \\(m\\) ranges from 65,112 to 231,600 retained rows, so the `4 B × m` links table grows from 255 KiB to 906 KiB. On Intel's Skylake and Comet Lake cores, each private L2 cache holds 256 KiB: small-\\(m\\) blocks stay mostly L2-resident, whereas large-\\(m\\) blocks spill into shared L3—creating a sharp negative linear-fit intercept (`−42.1%` on VM) and adding another `+15%` to the i9 per-row slope when ten threads contend for L3.

## The mathematics

Let \\(S\\) be a well-formed `WordIET` representing \\((\\mathrm{LF}\_L, L)\\) on the retained prefix \\(\[0, m)\\) (`m = S.totalWidth`), and let \\(\\Psi\_m = S^{\\mathrm{flip}}.\\mathrm{eval}\\) be the wired forward [first-return map](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/blog/2026-12-19-costs-defined-by-the-proof/index.md>). Starting from any retained row \\(p \< m\\), iterating \\(\\Psi\_m\\) for \\(k\\) hops collects the concatenated tour words (`tourWords`):

\\\[ \\begin{aligned} \\mathrm{tourWords}(S, p, 0) &amp;= \\varepsilon, \\\\ \\mathrm{tourWords}(S, p, k + 1) &amp;= S.\\mathrm{wordAt}(\\Psi\_m(p)) \\mathbin{\\Vert} \\mathrm{tourWords}(S, \\Psi\_m(p), k). \\end{aligned} \\\]

Because the original BWT starting row \\(\\mathrm{origPtr}\\) need not lie inside \\(\[0, m)\\), [`LeanBwt/Inversion.lean`](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean>) ([Proving what unsafe Rust takes on trust](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust/index.md>)) defines the intrinsic starting offset and starting row whenever \\(\\mathrm{origPtr}\\)'s forward orbit meets \\(\[0, m)\\):

\\\[ \\begin{aligned} r\_0 &amp;= \\mathrm{startOffset}(\\pi, m, \\mathrm{origPtr}) := \\min\\{\\, r \\ge 0 : \\Psi^r(\\mathrm{origPtr}) \< m \\,\\}, \\\\ p\_0 &amp;= \\mathrm{startRow}(\\pi, m, \\mathrm{origPtr}) := \\Psi^{r\_0}(\\mathrm{origPtr}). \\end{aligned} \\\]

Then `startRow_spec` proves \\(p\_0 \< m\\), \\(r\_0 \< |S.\\mathrm{wordAt}(p\_0)|\\), and \\(\\pi^{r\_0}(p\_0) = \\mathrm{origPtr}\\).

How many hops must the chase take to emit all \\(n\\) bytes of the block? `LeanBwt/Cost.lean` defines `tourLength` as the minimum number of \\(\\Psi\_m\\) steps whose accumulated words reach the remaining byte count \\(n - r\_0\\), and proves `tourLength_eq_totalWidth_of_singleCycle`: whenever the BWT permutation \\(\\pi\\) is a single \\(n\\)-cycle (which holds for every primitive block, and for 233/233 Open Wikidata blocks), the tour visits every retained row exactly once:

\\\[ L\_{\\text{tour}} = \\mathrm{readoutTourLength}(S, p\_0, r\_0, n) = m. \\\]

Multi-lane chasing partitions this single cycle of length \\(m\\) at \\(A\\) anchor vertices (\\(A = 96\\) in the shipped code) \\(a\_0, a\_1, \\dots, a\_{A-1}\\) into \\(A\\) disjoint directed paths whose lengths sum identically to \\(m\\). Because every lane follows the exact same deterministic edges \\(\\Psi\_m\\), concatenating the recorded segments in the order in which the cycle visits their anchors produces the exact same \\(m\\)-code sequence as a single sequential chase.

## Formal statements in Lean

`LeanBwt/Inversion.lean` defines the tour walk and intrinsic starting pair, while `LeanBwt/Cost.lean` proves that `tourLength` suffices for exact readout and equals `m` identically on every single-cycle block.

| Declaration | Kind | Source | Role |
| --- | --- | --- | --- |
| [`LeanBwt.tourWords`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.tourWords>) | `def` | [Inversion.lean:34](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L34>) | Iterates `S.flip.eval` (`Ψ_m`) for `k` hops from starting row `p`. |
| [`LeanBwt.startRow`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.startRow>) | `def` | [Inversion.lean:54](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L54>) | Identifies the unique retained row `p ∈ [0, m)` whose return word contains `origPtr`. |
| [`LeanBwt.startOffset`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.startOffset>) | `def` | [Inversion.lean:49](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L49>) | Exact byte offset of `origPtr` inside `startRow`'s return word. |
| [`LeanBwt.tourLength`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.tourLength>) | `def` | [Cost.lean:451](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L451>) | Minimum number of `Ψ_m` tour hops required to spell all `n` bytes. |
| [`LeanBwt.tourLength_eq_totalWidth_of_singleCycle`](<https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.tourLength_eq_totalWidth_of_singleCycle>) | `theorem` | [Cost.lean:791](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L791>) | Proves `readoutTourLength = m` on every primitive (single-cycle) BWT block. |
| [`LeanBwt.CarriedFacts.visits`](<https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.visits>) | `def` | [CarriedFacts.lean:236](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L236>) | Count half-map crossings and modeled four-way LRU misses in canonical visit order. |
| [`LeanBwt.AdditionalFacts.windows`](<https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.windows>) | `def` | [AdditionalFacts.lean:128](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L128>) | Count non-primary windows that can receive a first singleton seed during wiring. |

## Rust implementation

Both the single-thread/streaming route (`phase1_setup`) and the 10T direct deferred-tour route (`Program::record` → `chase_pages`) reach the chase through `chase_pages` in `src/open/out_tail_tour.rs`, so both choose between the same two kernels: `run_out_u16_const_bits` with twelve lanes when a row index takes 17 or 18 bits, and the 8-lane `run_out_u16_v2_fast` for any other width.

| Function | Source | Role |
| --- | --- | --- |
| [`Arena::run_out_u16_const_bits`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1632>) | [src/open/out\_tail\_tour.rs:1632](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1632>) | Default since v0.5.35 when a row index takes 17 or 18 bits: 12-lane interleaved pointer-chase kernel, compiled once per width, writing 32-step quanta of 16-bit word codes to tour pages. |
| [`Arena::run_out_u16_v2_fast`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1510>) | [src/open/out\_tail\_tour.rs:1510](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1510>) | Fallback for every row-index width other than 17 or 18 bits: the 8-lane kernel, with the width as a run-time argument and the same 32-step quanta and tour pages. |
| [`Arena::phase1_setup`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L964>) | [src/open/out\_tail\_tour.rs:964](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L964>) | Checks the block and calls `chase_pages` with the tour pages at the end of the output buffer. Used by every route but `decode_parallel`'s. |
| [`Arena::chase_pages`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1002>) | [src/open/out\_tail\_tour.rs:1002](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1002>) | Places the 96 anchors and their sentinels in `links`, picks the 12-lane or the 8-lane kernel, and puts the links back. |
| [`trace_cycle`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1980>) | [src/open/out\_tail\_tour.rs:1980](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1980>) | Follows `follower` from segment 0 to give the 96 segments in the order of the text, or refuses if they are not one cycle. |
| [`Program::record`](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L187>) | [src/open/out\_tail\_tour/program.rs:187](<https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L187>) | Runs `chase_pages` into a separate page buffer for `decode_parallel`, which spells the block later, straight into its place in the result. |
| [`count::cache`](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L162>) | [research/composition-probes/carried-facts/count.rs:162](<https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L162>) | Research model. Replay canonical visit addresses without interleaving or prefetch. |

## Cost decomposition

Every measurement in this section was taken on the 8-lane kernel, `run_out_u16_v2_fast`: the hardware counters on v0.5.33, and the per-block fits on builds of the same period. For the 12-lane kernel this page has only its effect on whole decodes ([Levers tried](<#levers-tried>)), with no stage counters or price per row.

On that kernel, the chase is the cleanest **backend-bound** stage in the entire decoder: 55.1% Backend Bound at 1T, 56.2% at 10T streaming, and 60.2% at 10T direct, with barely 4% Bad Speculation and an IPC around 1.1–1.3. On physical i9 hardware (`distillate-i9` `m3`), `m` alone explains **\\(97.3\\%\\)** of block-to-block settled-walk time at 1T (`2.69 ns/row`) and **\\(97.5\\%\\)** at 10T (`3.09 ns/row`), directly measuring the `+15%` L3-contention penalty when ten workers chase concurrently.

### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
| --- | ---: | ---: | ---: | ---: | --- |
| 1T `decode` (default) | 759.2 M (12.6%) | 1.09 | 1.21 | 1.94 | 40.1 / 3.8 / 1.0 / 55.1% |
| 1T `decode` (`jcc32`) | 704.6 M (11.9%) | 1.11 | 1.33 | 1.90 | 40.4 / 0.5 / 1.0 / 58.1% |
| 10T stream (default) | 724.0 M (14.2%) | 1.09 | 1.27 | 1.99 | 38.6 / 4.0 / 1.2 / 56.2% |
| 10T direct (default) | 831.6 M (11.5%) | 1.11 | 1.12 | 2.01 | 34.6 / 3.5 / 1.6 / 60.2% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | \\(R^2\\) | RMSE / Int | Fitted slopes |
| --- | --- | ---: | --- | --- |
| chase\_or\_walk (VM 1T direct) (184.7 µs) | `m (tour_len)` | **0.9627** | 14.8 µs (8.0%) · -42.1% | `m` 2.30 ns |
| settled\_walk (i9 1T min, \#m3) (358.1 µs) | `m (tour_len)` | **0.9732** | 14.6 µs (4.1%) · +14.5% | `m` 2.69 ns |
| settled\_walk (i9 1T jcc32 min) (357.0 µs) | `m (tour_len)` | **0.9744** | 14.1 µs (4.0%) · +15.2% | `m` 2.65 ns |
| settled\_walk (i9 10T min, \#m3) (404.2 µs) | `m (tour_len)` | **0.9746** | 16.4 µs (4.0%) · +12.8% | `m` 3.09 ns |

### Inside the stage

From the cost map (`analysis-summary.json`), physical i9 `distillate-i9` `m3` per-block settled-walk timings, and `#3718` stage counters. All were measured on the 8-lane kernel (`run_out_u16_v2_fast`), before the 12-lane kernel became the default in v0.5.35.

| Sub-stage / component | Count or share | Measured cost / mechanism |
| --- | --- | --- |
| Working-set scaling (`4 B × m` links table vs 256 KiB L2) | m = 65,112–231,600 rows → 255–906 KiB links table (mean 445 KiB) | Superlinear in `m`: VM intercept −42.1% (`2.30 ns/row`), resid corr `chase_miss32 = −0.632` |
| Physical i9 1T vs 10T L3 contention (`distillate-i9` `m3`, `settled_walk`) | 26,567,581 tour hops across 233 Open blocks (`max \|tour_len - m\| = 0`) | `m` slope rises +15% from 1T (`2.69 ns/row`, R²=0.9732) to 10T (`3.09 ns/row`, R²=0.9746) |
| Branch-alignment sensitivity (`1t` default vs `jcc32` in `#3718`) | 759.2 M cyc (IPC 1.21, 55.1% BE) default vs 704.6 M cyc (IPC 1.33, 58.1% BE) `jcc32` | −7.2% cycles in `jcc32` on 1T (`chase_or_walk` is the one stage that shifts under 32B alignment) |

## Permutation atlas role

**Atlas role: Consumer.** The tour's chase is the direct consumer of the permutation atlas. Its entire runtime is \\(m\\) hops times the cache-level price of a random hop at working-set size `4 B × m`. Shrinking \\(m\\) (fewer retained rows) or moving hops from random L3 latency toward sequential L1/L2 latency (by relabelling retained rows) attacks both factors of that product directly—and also shrinks downstream [spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/spelling/index.md>) and [wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/wiring/index.md>) simultaneously.

## Levers tried

The decoupled chase is kept in both widths, the 12-lane `run_out_u16_const_bits` (shipped in v0.5.35) and its 8-lane fallback `run_out_u16_v2_fast`, as is v0.5.33's deferred interval tour (`Program::record`). The table also lists a 12-lane chase as killed, and the two results do not conflict. `wide-lane-chase` widened the 8-lane kernel as it stood, with `bits` still a run-time value: the shift count and the mask held registers that the extra lanes needed, so lane state spilled onto the stack at 12 and at 16 lanes. The kernel that shipped compiles a separate copy for each of 17 and 18 bits, which gives those registers back, and 12 lanes then run without a spill. Elsewhere, replacing the pointer chase with index-order splice contraction (`splice-contraction-step`) proved slower per row on the i9; and offline atlas consumers (`F1a`, `F4a`, `top-3gram-flat`) showed that cutting chase time in half or better is straightforward *if* the constructor can be made cheap enough—none of their constructors came within 2× of break-even.

| Lever | Status | Change | Measured outcome | Record |
| --- | --- | --- | --- | --- |
| Decoupled 8-lane chase into u16 code pages (`run_out_u16_v2_fast`) | **Kept** | Overlaps 8 independent cache-missing pointer loads in 32-step quanta with zero register spills. This stage's only kernel in v0.5.33 and v0.5.34, and since v0.5.35 the fallback for row indices of other than 17 or 18 bits. | On v0.5.33: 55–60% backend-bound on i9 (3.8–4.0% BadSpec); MLP hides most L3 latency. | [Four lanes forward](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/blog/2026-11-28-four-lanes-forward/index.md>) |
| 12-lane chase with a compile-time index width (`run_out_u16_const_bits`, `chase-wide-const-bits`, v0.5.35) | **Kept** | Compiles the chase separately for 17-bit and 18-bit row indices, so the shift and mask are immediates and 12 lane states fit in registers. | 0 lane spills. Alone on i9, whole-decode time ×0.956 \[0.925, 0.988\] at 10T (`par_fused`, Wikidata x4), but ×0.983 \[0.953, 1.014\] in the `jcc32` build, where the interval includes no change, so it was not adopted alone. Shipped as part of `worker-kernel-stack`, which together measured ×0.914 \[0.882, 0.946\]. | [i9 readback](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-overnight.md#earlier-i9-comparisons-used-to-choose-the-parent>) |
| Deferred interval tour (`Program::record`, v0.5.33) | **Kept** | Finds the block's exact output size first (`interval_rle::edited_length`), then chases into a separate page buffer, so the block can be spelled straight into the contiguous destination. | −9.0% `decode_parallel` API time at 10T on i9 (160.4→145.6 ms, 5.76 GB/s). | [v0.5.33 release](<https://github.com/lmmx/mibz2/releases/tag/v0.5.33>) |
| 12-lane &amp; 16-lane scalar chase with a run-time index width, and AVX2 `vpgatherdd` (`wide-lane-chase`) | **Killed** | Raised decoupled chase lanes from 8 to 12/16 (scalar and gather) to extract more MLP. `bits` stayed a run-time value, unlike in the 12-lane kernel that shipped. | Scalar spilled 24 (12L) and 42 (16L) `rsp` ops vs 0 at 8L; failed frozen spill/speed rule. | [frontier/dead-ends.tsv](<https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv>) |
| Boxed 8-lane forward walk on 4 KiB slabs (`boxed-wide-lanes-i9`) | **Killed** | Ran 8 forward lanes on boxed slabs without the flat arena on i9. | Stopped on i9: failed adoption gate across 18 Williams rounds. | [frontier/dead-ends.tsv](<https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv>) |
| Index-order splice contraction (`splice-contraction-step`) | **Killed** | Replaced random pointer chase with sequential index-order doubly linked splice contraction. | 7.20 ns/row (6.06 with free predecessors) vs 5.10 ns/row for chase-4 on i9 (`m = 116,600`). | [frontier/dead-ends.tsv](<https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv>) |
| Offline atlas consumers (F1a / F4a / top-3gram-flat) | **Killed** | Aggressive permutation compression cutting held-out walk time from 80 ms to 26–40 ms (21 ms on top-3gram-flat). | Constructors cost 2.2–2.6× (online) or 27–37× (offline) the entire control. | [Stage docs &amp; atlas journal](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-stage-docs-and-paper-priced-atlas.md>) |
| Change physical order or anchor placement | **Stopped** | V1–V5 test successor mailboxes, epoch colouring, local contractions, paired page literals and seeding windows from singleton writes. | Colouring adds 6,148 model misses. Only three disjoint unit translations qualify. Even at a cold L3 price the 17,561 singleton seeds save under 0.04 ms before probes. | [Handoff screen](<https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs>) |

## External primitive catalogue

Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](<https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json>).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `chase_k4` (`avx2_gather_step_k4`) | `scalar_k4` | Ainsworth &amp; Jones 2017 (public literature) | 0.450 (1.72) | 0.451 (1.72) | 0.368× (`pbig_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [ref](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |
| `chase_k8_gather` (`avx2_gather_step_k8_vpgather`) | `avx2_vpgatherdd_k8` | Intel AVX2 ISA (clean-room idiom) | 0.951 (3.63) | 0.952 (3.63) | 0.778× (`pbig_ref`) | [spec](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py>) · [simd](<https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs>) · [lean](<https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean>) |

## Open questions

1. **Lowering \\(m\\) cheaply on paper first (Rank 3 in [\#3759](<https://github.com/lmmx/mibz2/pull/3759>)).** In the `#3759` cost planner, `m` (`tour_len`) drives `wiring + chase_or_walk + spell_settle` = **427.5 ms (40.4% of 10T CPU)**—with chase itself, priced on v0.5.33's 8-lane kernel, carrying `78.6 ms` 1T / `48.6 ms` 10T CPU headroom (`0.51 ns/row` 1T port-6 floor; `0.93 ns/row` 10T L3-latency floor over 6 effective LFB lanes). Any cheap 25–40% reduction in `m` whose added construction CPU stays \\(\\le 0.35\\)–\\(0.50\\times\\) the `m`-side savings adds **\+1.0 to +1.8 GB/s** on `10t_par_fused`, ruling out naive `LIMIT < 16` or strip-exploding fanout-1.
2. **Row relabelling to reduce L2/L3 misses.** Relabelling the \\(m\\) retained rows so that \\(\\Psi\_m(k)\\) lands closer to \\(k\\) in memory would convert random L3 hops into sequential or L2-local hops. Pricing the relabelling pass against the `+15%` 10T L3 penalty and superlinear working-set curve will decide whether to build it.
3. **Why `jcc32` cut the 8-lane kernel's 1T chase cycles by 7.2%.** In `#3718`, measured on v0.5.33, `chase_or_walk` was the only stage where 32-byte branch alignment moved cycles appreciably at 1T (759.2 M → 704.6 M cycles, IPC 1.21 → 1.33). Pinpointing which loop branch in `run_out_u16_v2_fast` straddles a 32-byte boundary may recover that saving cleanly without a global compiler flag. The 12-lane kernel already aligns its outer loop to 64 bytes, but whether it still has a `jcc32` gap at this stage has not been counted.

---

Previous: [5\. Wiring](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/wiring/index.md>) · Next: [7\. Spelling](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/spelling/index.md>) · Back to [Decoder stages](<https://lmmx.github.io/mibz2/pr-preview/pr-4167/stages/index.md>)
