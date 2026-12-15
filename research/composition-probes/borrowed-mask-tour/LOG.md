# Borrowed masks for the OSF tour

Base b3770017298f3418def43242cd04c4d6223c5206, decoder-composition--borrowed-mask-tour.
VM exploration only. Budget through 2026-12-16 12:45 UTC, at most 32 distinct
designs and 2500 full decodes including warmups. No queue, production or safety
changes. Preserve exact bytes, errors, refusal and fallback. Any divergence
voids that candidate. Use pinned 1.99.1 and bench/wikidata.json, train on
windows 0–5, reserve 6–11 for a frozen comparison. Stock is the same source,
flags, input, route and output contract with no patch. Report whole CPU, wall
and high water RSS including preparation, placement, verification by decoder
and CRC. Validate separately against independent decompression and malformed
controls. No inference about workstation speed.

## 1. Before data

The previous packed32-limit-l2-overlay-open M3 got a safe branchless loop
but missed the memory gate. OSF now pays the page storage, and a reusable
constructor may have left initialized slack. Measure stock paid phase 1
including anchor retirement on train. Grant free phase 1 as an optimistic
ceiling only. If it exceeds 6% of single-thread time, try a const-width
masked quantum with borrowed padding. Also price a fully paid allocated
control if fewer than 90% of visits qualify. No change to phase 2.
Preserve the real cycle proof and stock fallback, including multi-cycle
inputs. Pursue distinct rescues if the dominant exposed cost has a concrete
removal. Shortlist at >=2% median whole CPU saving on three alternating
train pairs, or >=15% phase saving for a further composition. Use 5% whole
as the threshold for a substantial lead. A timing-instrumented build only
prices phases. Compare uninstrumented binaries separately.

Train serial stock_diag, one copy with byte check, data/oracle.{txt,log}:
13,166,114 visits across 118 tours. Phase 1 took 19.65 of 283.47 thread ms
(6.93%, including byte check and logging in denominator), spelling 40.63 ms.
Only 6,970,466 visits qualify for borrowing (52.94%). Proceed to borrow and
grow per rule. Borrow and grow dispatch the same const-width leaf once per
quantum. Grow charges exact reserve and zeroing once per high-water mark.

Mask screen (grid.py mask stock borrow grow stock_diag borrow_diag grow_diag).
Both miss. Train ratios 1.077 and 1.209, phase 1 totals 36.30/33.84/38.87 ms
(stock/borrow/grow). Large VM variation, even within stock. No speed inference.
objdump of grow's quantum::<17> has one backedge, no loop range branch.
Increasing retained padding is not justified. The remaining 78.4 ms per two
copies of spelling suggests removing interpretation from the transfer.

## 2. Addressable spelling, before data

Use the 32-byte overlapping write from rle-certified-packed-direct-out
V3B and the cycle-tape emitter interaction result, but without a fixed 32
bytes per code, a dedicated slab or a dual dictionary. Treat the u16 on the
already paid tape as a scaled address. Cost oracle on stock train: count exact
visits of each length and size a no-sharing variable-slot representation from
every band. Require >=90% of visits <=32 B and >=85% of blocks fitting
the spare forward code domain at 16-byte granularity before implementing.
Ceiling is the observed phase 2 (over 15% CPU), not a saved-time claim.
Compare paid variants at 16 and 8 bytes per address unit with a single
32-byte fast transfer, stock otherwise. The 8-byte form can force a
fallback on oversized dictionaries, which counts. Same train thresholds
as stage 1. No competing slot8 hot tier, word classification masks, RLE
edits or page settlement. Keep the stock order and evacuation.

The price build reports 95.37% <=32 B, with 118/118 and 116/118
fitting 16- and 8-byte units, max 86,592 and 75,280 bytes. Proceed.

Screen units (grid.py units stock unit16 unit8 stock_diag unit16_diag unit8_diag):
unit16 1.034, unit8 0.947. Phase ratios 0.864 and 0.820, with unrelated
phase 1 also at 0.881 and 0.817. The apparent lead earns diagnosis only.
Stock varies by 1.87x. Scope future screens to local alternation within
windows, equal order, same fold, median paired log-ratio over windows and
rounds. Advance at >=2% whole CPU in train or >=15% phase for a further
distinct composition. Price Ir, branch instructions and simulated misses
on w00 with Callgrind 3.24 (one serial decode including verification).
No inference to hardware counters. Stock versus unit8 and unit16.

Local paired diagnostic (pairs.py local unit8 unit16) reversed the ranking:
unit8 1.027 (11/24), unit16 0.946 (14/24). No reliable win yet. w00 Ir
+3.55% on unit8 despite 5.7% fewer simulated conditional misses, 265320
indirect branches versus 245945. All 5 original arms match all 840 guard
outcomes including full bytes and errors (see guards.txt).

## 3. Before optimizing the cost exposed by the scaled addresses

Test 16-byte units with a fixed, bounded record arena and overlapping writes
in construction. Use a single hot output loop and 32-byte chunks in place
of general long copies. Keep 32 readable/writable bytes of slack. Contrast
against a 16-byte hot loop on the same layout. Measure w00 instructions,
train signed paired CPU on six windows, 6 rounds, same cutoffs. Byte gate
on full train. No held selection. The construction cannot clobber the
header on a refused attempt. The variable record and the existing flat
bump tape are disjoint. Demand at least 1% fewer total instructions or 2%
whole CPU before spending further on this layout.

Stop both accelerated arms. fast16 1.046 (13/36), fast32 1.037 (15/36)
in fast.tsv. Indirect branches fall from 245945 to about 84k, but total
instructions rise to 328.4M and 329.2M against 295.5M. Guards identical.
No mask or scaled-string design advances. No inference from isolated time.

## 4. Compact admission and folded construction, before data

The narrower tour has hit its stop. Change the point of composition.
See the 27 November mtf-fold-batch-measure STOP (#1234), the still blocked
streaming-admission protocol, preserved 16f37aa2 and the 7 December
mtf-rle2-handoff-split oracle. Old OFF→ON saved 3.38% worker CPU but paid
an entire failed first pass on text and staged runs. The earlier
streaming cutoff checks state during a fold. Do not reopen that verdict or
exercise that claim. Instead ask whether *before* the fold the compact
handover's own length and sampled runs can cheaply exclude wasted work,
and whether the batch can feed the current OSF pass without a record table.
New disposable overlay only. No edit of unsafe kernels or production sources.

Use a prefilter on compact length 1/24..1/4 of the bound (prior full block
range from runs/fold.rs), skipping sparse-256. A prefilter miss always uses
stock. Every positive still pays the exact fold admission and late fallback.
Census via stock scanner on train and the six ab gen scale 8 guards. Require
at least 90% of Open train blocks selected and <=10% of text and runs blocks
selected to use that gate. Otherwise price sampled literal density as the next
test. Compare eligible fold with stock and unguarded fold under current OSF
using actual compact handover. No held data until selection is frozen.
Decision at >=2% worker or whole CPU reduction or >=2% total instruction
saving for a second composition, with the same malformed guard and no
competing direct entropy decode, queue layout or zero-fill edits.

The length-only guard fails: 118/118 large training blocks selected,
1/30 text and 1/1 runs selected. Those runs are 72.83% literals and 5
large training blocks exceed 70%. Fitted second screen: require <=70%
literal symbols in 16 evenly spaced contiguous 128-byte windows. Test the
same coverage criterion. No decoder decisions are certified by the sample.

Sample qualifies, 109/118, 1/30 and 0/1 respectively. Compare stock,
fold (ungated), foldgate and foldslot. The latter reuses the existing
constructor's Slot8 and thick routine for complete runs, following the
preserved F8 sink but without the old record-based streaming cutoff. Test
the same gates. No raw-pointer changes, no paid slot claimed for RLE1.

folds.tsv: old fold 0.954 (19/36), gate 1.002 (18/36), gated
Slot8 0.966 (19/36). w00 overhead +4.06%, +4.15%, +1.88% Ir.
The new selector reduces paid text refusals from 30 to 1 in bz_w2, runs
from 1 to 0, qualifying for further work. No conclusion on speed from
a bare majority. Raw and gated use the same existing safe sink.

## 5. Recover the mark once, before data

The marked thin row is unique. Most of the paid batches used the checking
loop in foldslot. The F8 prototype accumulates a sum in the unsafe producer
to skip those checks. Instead retain the start (m,pos) of a register batch.
The existing thick routine still handles the marked strip, including any
split. At batch exit the two monotone endpoints identify whether the mark
was crossed. Only then replay that batch's widths to recover a thin mark.
At most 512 words revisited. This removes per-run tests without touching
the unsafe producer. Test this alone and with the earlier borrowed mask
(2x2 with foldslot and masked foldslot). If no arm saves >=2% on train
or >=2% Ir move on. If any qualifies, take best by median of per-window
paired CPU ratios for further control. 8 alternated rounds.

recover.tsv: foldslot 0.966 (27/48), mask 1.006 (22/48), once 0.968
(26/48), oncemask 0.912 (31/48). w00 Ir for once and oncemask
are +0.15% and +0.90% vs stock. Conditional simulator misses fall by
~4%. Select foldslotoncemask. Selection in a noisy VM can easily find
a false lead. Confirm on the joined training half for 24 counterbalanced
pairs, one warm then one measured copy, stock vs selected. Require median
serial CPU <=0.98 and >=16/24 wins before separate held or parallel
confirmation of the fold. No native worker counts inferred from VM.

recheck.tsv: 0.9957, 12/24. Stop fold and its mask combination here.
All three new variants pass the malformed and valid controls. This screen
does not justify consuming the held inputs.

## 6. Borrow the dead rule domain during induction, before data

The mask chase failed on coverage. Induction has a stronger property:
arena_words admits 8 * (3 ns + 3) words for Narrow after the strip header,
although OSF needs just 4 per node there. The next power of two times
four fits without any growth. That gives a safe Rust leaf with a static
upper bound on every neighbor index. Cost ceiling on stock w00:
46.73M Ir (15.8% total) and 324k simulated conditional misses attributed
to the two leading source rows of induced_out_scratch_flat_with. This
includes setup and seal. Use the existing 2.67M cut census across 233
blocks (open-strict-suffix-price) and its 8.41M logical strict stores.
The separate strict entry test in open-strict-phase-loop lost on generated
work. endpoint-packed-tie also lost. Use the tail registers of the top3gram
hybrid investigation without its full constructor. Leave each moving
list's final next and sentinel prev unconstrained. A proper move needs
only predecessor and interior successor. The equal-width move can use
the same operation with the other node's predecessor instead of that node.
No grouping, lookahead, changed record, word or arena allocation. Restore
both end invariants before assign_bottom. Keep Wide and spirals on stock.

Screen stock vs bounded, holes and their combination. Price real training
coverage and elimination share first. Implement if at least 90% of ordinary
steps fit two static bounds and elimination costs >=7% of serial wall,
or use the dynamic arm only if time clears. Demand byte and error parity.
Require >=2% full w00 instruction reduction, >=10% full w00 simulated
conditional miss reduction, or >=2% median CPU and 2/3 wins on six joined
train pairs to advance any combination. A generated-work win still needs
an independent timing confirmation. Test straight branch orientation and
one merged update as needed. No changes to active Flat representations.

cutprice: 1,311,186/1,311,186 training cuts fit a single 16,384-node
domain with >=65,536 pre-existing initialized arena words. All 118 blocks
ordinary. 25.996 ms of 267.30 ms wall (9.73%) on the diagnostic decode.
This permits three designs. cutbound uses the old scalar updates with the
static range. cutholes uses stale tail successors and checked dynamic
indices. cutboth is the conjunction. The index mask is an identity on all
live handles, never an admission test. Keep the source cap test too.

cutbound 291.473M Ir, cutholes 294.896M and cutboth 288.932M,
against 295.523M stock. Together -2.23%, including an extra 1.914M
beyond the separate reductions. Screening CPU 1.144/0.982/1.079 with
2,3,2 victories of six. Only cutboth earns a generated-work follow-up.
Source attribution on its w00 profile: 68,991 and 38,471 simulated
conditional misses at width decisions, 49,953 and 24,581 at the two
empty operands. The adjacency branches together have 438.

## 7. Unify the two dominant tests, before data

Test cutmerge, a single index-selected splice retaining the adjacency
branch. Also exploit the 32-byte write guard already paid in FlatSlice.
When both handles have lengths 0..16, write both payloads speculatively
and advance only when both nonempty. On an empty operand return the
other handle, with no birth and unchanged capacity. Dead trailing bytes
do not participate in logical words. This is the same word representation
with no tagged registers or monoid, computed in the ordinary Flat arena.
Compare on cutboth both separately and together (cutmerge, cutguard,
cutblend) under the stage 6 rule, then confirm the lowest-miss survivor
vs stock and cutboth. Incremental test must remove >=5% w00 conditional
misses or >=1% Ir vs cutboth. Do not extrapolate simulation to speed.

Results: cutmerge 296.421M Ir / 1,141,408 Bcm, cutguard 292.914M /
1,109,482 and cutblend 299.601M / 1,076,803. Only cutblend passes the
conditional-miss gate at -10.65% vs stock and -7.74% vs cutboth, but it
adds 1.38% instructions vs stock. CPU ratios 1.042/1.019/1.011. The
standalone transition check exhausts every prefix on 1..5 labelled nodes
with arbitrary second permutation and widths 1..3. Both code paths, with
and without the guard, agree through 243,187 prefixes per schedule.

Confirmation rule: 24 joined training pairs, measured as before, stock
vs cutboth vs cutblend. Freeze <=0.98 median CPU and 16/24 wins, and a
ratio <=0.98 of lower-quartile CPU (sensitivity to high VM preemption).
No outliers excluded. Use held data only for a candidate clearing all
three. Stop here otherwise. No i9, production or performance-policy claim.

linkconfirm.tsv: cutboth 0.98556 (15/24), Q1 ratio 0.98813,
cutblend 1.01923 (11/24), Q1 ratio 0.99997. Close these changes.
All six variants match the stock error and output digest. No held use.

## 8. Borrow the end of the worker's verified output, before data

A changed boundary now worth testing is the compact whole-block worker
feeding the parallel output assembler. In #2391's zero-handover descendant
(zero-handover-high-concurrency-pipeline/REPORT.md) 198/431 blocks contributed
0.005% of bytes yet still incurred handovers. We saw 102 small training
blocks. Before #3366 a reader copied serially. Now each emitted tiny
buffer also owns a ticket for the copiers, competes for a pooled buffer
and can stall a much larger block. A completed OSF buffer at its logical
end can instead accept a tiny block via the sequential compact decoder.
The same output does both jobs. No independent output prefix is predicted.

Reuse the measured code of whole-pool-parallel-copy (#3429) as the matched
control with its machine-specific eligibility predicate bypassed explicitly
for both pool arms on this VM. Preserve its scanner view limit and genuine
chain refusal, and compare stock decode_parallel independently. The
coalescing arm borrows one level value to suppress the secondary job, then
verifies the exact successor bit, full block and CRC and counts two rotations
at stream commit. Never skip a magic on size evidence. Run stock on every
refusal. Stop speculating for >4096 RLE2 rows in a guessed follower. Use
<=1024 compressed bytes to next magic as the guess, never cross a header.
Predict spare room with 4096 extra bytes and price all growth. Pre-screen
on train using the real finder's gap distribution. Require at least 30%
fewer jobs for this packet form. If it misses, re-examine the delivery
cost instead. Any content-specific routing remains separate from this
mechanical test. No changed assembly safety argument or new unsafe.

Compare the full fresh Vec through return on the joined train half at 3
worker threads, no reuse between calls, including setup, full validation,
assembly, shrinking, fallback and joins. Process CPU and RSS also include
input load, output destruction and fixed-cost reporting, wall times exclude
those. Use 12 counterbalanced pairs of all arms. Initial lead requires
>=3% wall and >=8 wins with <=1.05 CPU vs matched base, and better whole
wall vs stock. A route-only effect is separate. A new scheduling change
needs an identified obstruction. The same 32 design and 2500 full-decode
budget stands. 18 designs through step 7. Preserve the held half.

gaps.tsv: 97/220 candidates attach (44.1% fewer jobs). Implement with
three routes in the same paired executable. stream is the unchanged
decode_parallel call. base and pair use the same bounded #3429 worker
and copier code with a mode set before workers launch. In addition
compare against a control built directly from unpatched source to see
whether inclusion in this executable shifts the stock result. No warmup
per process for fresh-Vec latency. Check all bytes independently off-clock.

handoff.tsv: pair accepted all 12. Relative to the same worker base,
1.0234 wall (5/12), 1.0105 process CPU, 0.9692 RSS (12/12). Stop pair.
There is a real route question. Unmodified whole decode took 1.3369
times the pool wall (separate stock), 1.2999 in the same binary. This VM
uses eager Cells at three workers. These data give no attribution to
compact scheduling or to any new construction.

## 9. Can the transfer survive an equal-kernel comparison? Before data

Hold the actual Open workers and output contract constant. Use #3429 as
above, and a diagnostic copy of decode_parallel_shaped selecting the same
OpenCells via the existing explicit worker interface. Compare inline
placement (Shape.copiers = 0) and shipped parallel placement in both;
the stock unmodified stream also remains in the cell. This is a causal
control, not a change to the separately owned low-thread worker default.
All counts as step 8. Test 16 balanced fresh-Vec rounds at three workers
on CPUs 0,2,4. If the entire advantage vanishes (<3% at matched kernel),
seek a distinct cost centre. If either matched placement saves >=5%
median wall with >=11/16 wins versus its other execution path or placement
and <=1.05 CPU and RSS, test a paid rule and independent confirmation.
Do not extrapolate any of the original i9 queue results or dispatch this
probe to the workstation.

equal.tsv: base/open 0.9481 (11/16), CPU 1.0009, RSS 1.0065.
base0/open0 with inline copying 1.0009 (8/16), base/base0 0.8913
(13/16), open/open0 0.9250 (12/16). Median per-round interaction
(base/base0)/(open/open0) 0.9634, 10/16. base/stream 0.7352 (15/16).
This passes the development screen. All packet and control routes match
the reference through 63 valid and 246 malformed cases. 20 independent
four-block streams exercise all eight bit alignments, including second
block and combined CRC corruptions. Pair accepts 59/63 valid cases.

## 10. Pay for the route once, before data

Use #3429's worker view limit, bounded candidates, borrowed compressed
slice, true verification chain and shipped parallel placement as written.
Remove the packet experiments for these trials. This changes neither the
higher-count i9 selector nor the public worker plan at any count. New
research rule for whole Vec calls with 2..4 requested workers only, at
least 2 MiB compressed and a header. F4 probes the first 512 KiB. Want
at least two substantial jobs per worker in it, a gap of 4..128 KiB
between consecutive block magic candidates. These are speculative cost
hints. No member, filename, decoded length, special corpus metadata or
expected CRC triggers admission. Reuse all prefix candidates as the first
part of the actual work list. Complete the remainder with bounded stripes.
Any speculative failure drops the partial result before stock. No changed
initialization proof or new unsafe code. Contrast a discard-and-rescan
control to locate the cost of discovery. If there is no further saving
from reuse, attribute precisely. Do not present an existing kernel win
as an independent pool win.

Freeze the winner now as prefix reuse. Validate on train, the ab corpus
and all packet fixtures. Require both training and held halves to actually
use the pool and the six generated guards at three workers to stay on the
stream without reclassifying anything. A failure stops this exact rule.
Primary test on reserved windows 6..11, 24 counterbalanced fresh processes
per arm as in step 8, three workers CPUs 0,2,4. Compare prefix to plain
separate stock and same-binary stream (both required), same-kernel open
stream and rescan. Require <=0.90 median wall, >=18/24 victories and the
upper 95% paired bootstrap endpoint below 1 vs both stocks, with median
process CPU <=1.02 and high water <=1.03, for a substantial whole lead.
For specifically attributing an additional effect to the pool, require
<=0.97 wall with >=16/24 victories vs open. 10,000 whole-pair resamples,
seed 3200. Report paired medians, no censoring. Check 2 and 4 workers in
12 additional rounds for portability if the primary passes. Check guard
costs separately for any substantial lead. No extension of the 32 designs
or 2500 corpus equivalents. Preserve any scoped miss, without retuning on
the reserve or spending a workstation slot.

Primary: 24/24 accepted, prefix/plain 0.74651 [0.67881,0.78635]
(21/24), prefix/stream 0.77223 [0.72862,0.82710] (19/24). CPU
0.76306 and 0.79811, RSS 0.79128 and 0.78579. Pass for the whole
route. Incremental attribution fails: 0.97979 [0.83805,1.14638],
15/24 vs matched Open. The 0.94027 ratio vs rescan is not credible
as an estimate of time in 512 KiB of probing alone. Keep the full
uncertainty and measure the discovery operation separately.

Portability: same pinned CPUs 0,2,4 at 2 and 4 workers (the latter
oversubscribed). Each has 12 rounds including both stocks and the
matched open variant. Add a 4-vCPU check on 0,1,2,4, with 0 and 1
sharing L2. Apply the same whole wall and memory/CPU bars and scaled
9/12 wins as diagnostics only. All 6 fixed guard corpora get eight
fresh pairs vs both stocks at three workers. Flag a wall or CPU
regression >5%, or any speculative acceptance on them, for closer
examination. Include text x8, the old above-minimum risk. Check
allocation pressure and actual long-input fallback independently.

Portability: at two workers, prefix 0.7641/0.7700 vs plain/stream
(10 & 12 wins), 0.8668 vs matched Open (9/12). At four on three
CPUs 0.7296/0.6897 (12 & 12), 0.9301 vs Open (8/12). At four
on four vCPUs 0.6887/0.6862 (10 & 10), 0.9786 vs Open (8/12).
All three whole-route checks clear. Do not replace the primary with
the stronger two-worker observation. All guard cases use the stream.
Flagged screen differences: pattern 1.0511 and runs 1.1430 vs plain,
runs 1.0940 vs stream and records 1.0512, CPU 1.0835 vs stream.
Random and records also have implausibly large speedups in some pairs.
Pattern and runs return before searching a single byte on length alone.

## 11. Cost controls before follow-up

Investigate the three flagged guards in 30 more rounds, with A/A
controls on the same files and an identical decoder image. Expose the
actual cost of finding the prefix in the eligible small-worker case by
100 search repetitions on each file, reporting total median per search,
no subtraction from any timing. Preserve the first eight. Confirm the
incremental two-worker lead separately with 24 *new runs on the same
reserved bytes*, no refitting. Require <=0.95 wall and >=17 wins, upper
95% paired endpoint <1, vs matched Open, in addition to the same primary
gates vs both stocks. Repeatability on this workload only. No guard
loss is exonerated just because a confidence interval includes one.

confirm2: the whole lead repeats, 0.7099 vs plain, 0.7703 vs stream.
The pool-specific lead fails, 1.0404 vs Open (9/24). Guard repeats:
records 1.0251 and pattern 1.0065 vs same binary. Runs is 1.0996
[1.0066,1.1512] vs separate plain, 1.0135 [0.9386,1.1041] vs stream.
The two stock controls differ by 1.0674. Runs and pattern still pay
7.7% and 5.6% excess median CPU vs separate plain. Preserve this risk.
No production interpretation.

## 12. Separate allocation from placement, before data

The output-page-domains readback (#3466, code f21715c53427) identified a
large apparent gain that transferred to an unchanged four-worker pool
under glibc's allocator alone. It did not cross the low-count selector
with the same kernel, or account for page cost in our causal comparison.
The i9 #3429 receipt has also returned. Inspection with its own unchanged
scorer after checking final SHA-256 gives NOT-ESTABLISHED at 10T, API
0.9962 [0.9802,1.0125] with CPU 1.1114. Do not promote a forced
higher-count pool.

Run unchanged dispatch at 3 workers, 20 counterbalanced train rounds.
Cross prefix, matched Open and shipped stream with default policy and
GLIBC_TUNABLES=glibc.malloc.hugetlb=1 **in each individual child only**.
Add separate plain stock at both policies. Record user and system CPU and
minor faults. Require >=5% paired wall reduction on the same route,
>=14/20 victories, upper 95% paired endpoint <1, no more than 5% extra
CPU/RSS and <=0.5 faults vs default before crediting a page benefit.
Test interaction as ratio of per-round ratios on prefix/open; same bar
without the faults constraint. The selector remains frozen. Test the
mechanism further only for a distinct real effect. No allocator change
in library or user environment.

pages.tsv: prefix/default same-route ratio under the hint 0.94064
[0.85352,0.97242] (16/20), CPU 0.93005, RSS 1.01351. Median minor
faults 33,287.5 to 8,140, system ms 135.732 to 92.729. This is real
page relief. Prefix vs Open interaction 1.00791 (9/20), no incremental
effect established. Stock alone gained too. No library change justified.
deep.txt: median selector 0.356 ms in training, 0.238..0.278 ms on
rejected larger guards, 24 ns on small ones. This cannot directly explain
the 6% rescan ratio nor runs gap. Both sides of the 512 KiB seam, an
exactly aligned probe, mixed levels and late rejection through the last
block satisfy the differential check, including bit and block numbers.

## 13. Resource pressure and cost accounting before data

Check the frozen dispatch and stock in children with a 680 MiB address
space ceiling, the historical 8x-reserve pressure witness used by the
whole-output follow-ups. Check both ordinary and opt-in child glibc
settings. Use repeated scale-1 and smaller-BZh concatenations with a
known in-memory reference, and the train half. Avoid loading the reference
in the restricted process. Verify the exact length and full hash outside.
A pressure failure while stock returns is a separate block, not grounds
to adjust any prior result. No global limit or allocator changes.

pressure.txt: all 16 outputs passed including two allocator settings,
both controls, the train half and three 80 MiB outputs. The rule
selects the pool for 64 KiB level-9 concatenations but rejects both
1 MiB cases. Small regular members can mimic the target's marker density.

## 14. Reassign a copier only if its work is cheaper, before data

The 3-worker allocator experiment removes 43 summed system ms from a
106 MB decode. On the other hand the 10-thread i9 grid failed on wall
despite parallel copiers, and using zero copiers lost on this VM. Test
whether reducing the first-touch bill buys enough *concurrent* work to
move one copying slot to decoding. Keep total worker plus copier count
fixed and report it literally. Do not call 3 workers a 2-worker decode
or change a requested thread count. Still limit all decoder tasks to the
same 3 CPUs. This is a resource-allocation experiment, no public policy.

Use the actual admitted prefix, the same candidate list and checked
callback. Start with 2 decoders + 2 copiers vs 3 + 1, both with and
without glibc's advice, plus 3 + 2 to price dropping the copier alone.
All measurements include the real scan, speculative refusal, first
touch, decoder and copy threads, all CRC and the returned Vec. Compare
3 + 1 to matched Open 3 as a higher-resource reference. 20 joined
training rounds. Require wall <=0.95, upper paired 95% endpoint below 1
and 14 wins with CPU/RSS <=1.05 vs same-policy 2 + 2. Require the same
wall and win bar for the ratio of ratios before claiming page/slot
interaction. Confirm a passing result against same-worker controls before
any new use of the reserved data. Only a specific residual cost licenses
further variants. Existing high-thread hardware cell untouched.

slots.tsv and interaction.txt. 3+1 / 2+2 with default pages 1.08198
[1.03618,1.26148], 4/20. With the advice 0.86560 [0.81273,0.89100],
16/20, CPU 0.99566, RSS 1.00747. Paired interaction 0.75343
[0.59309,0.93295], 15/20. The screen passes. Against 3+2 the price
of one fewer copier falls from 1.142 to 0.99038. Against Open at 3
workers it falls from 1.18268 to 1.05156. This leaves a real problem
with a single copier under default pages. The submitter blocks on the
next completed piece even when it could place that piece itself.

## 15. Let the submitter place a ready piece before data

If the bounded channel is full, take the existing synchronous failed-
submission path on the caller. Keep the same disjoint destination carve,
drain and commit proof. Test the existing queue depth (q) and rendezvous
(z) with one copier, plus q for the two-copier layout. Default pages on
three CPUs. Pair each with its same-worker, same-copier blocking control,
also price 2+2, 3+2 and Open. Twenty joined training rounds. Require
wall <=0.95, upper paired 95% endpoint below 1 and 14 wins, CPU/RSS
<=1.05 vs matched blocking and wall <=1.02 vs blocking 3+2. Take at
most the best eligible arm to confirmation, break ties by lower CPU.
Repeat the page/slot interaction and same-worker controls independently
before further use of the reserved data. All correctness and work
requirements continue. No changes to installed code.

assist.tsv. Both ordinary queue-depth arms qualify against their
corresponding blocking arm. 3+1 q gives 0.86610 [0.81278,0.94739]
16/20, and 1.00745 against 3+2. Rendezvous is 1.02480 against 3+2
and misses. 3+2 q gives 0.93111 [0.77839,0.98592] 16/20 with CPU
0.91858 and RSS 1.00142, 0.92707 [0.88879,1.00434] vs Open. The
fastest eligible whole decode is 3+2 q (137.90 vs 145.02 ms for 3+1 q,
also lower CPU). Advance only that layout. The bigger relative rescue
against the slowest control does not choose the winner.

## 16. Fresh training confirmation before data

New balanced order seed 68131, same 20 complete joined repetitions,
same CPU list, fresh processes. Cross default and hinted allocation
with 2+2, 3+1, 3+2, 3+2 q, Open. Repeat section 14's page interaction
gate unchanged, including same-worker 3+2 and Open controls. For 3+2 q
repeat the section 15 wall, wins, interval and costs gate vs 3+2,
also require it against Open to earn a further whole comparison. Treat
hinted q as a separate diagnostic. No claim for any earlier held data
on these comparisons. A miss closes that direction. Inspect contention
and resource counts irrespective of timing.

reallocate.tsv, fresh process order. 3+1 / 2+2 with ordinary pages
1.07892 [0.97310,1.10995], with the hint 0.82905 [0.79214,0.91262],
17/20, CPU 0.97792 and RSS 1.00731. Interaction 0.80466
[0.72808,0.87087] 18/20. 3+1H / 3+2H 1.01910, / OpenH 0.96402
(12/20). With 2+2 the hint removes 41.82 system ms but gives wall
1.00196. With 3+1 it removes 57.57 system ms for wall 0.76555. Both
the physical cost and the dependency it gates matter. Caller help
3+2 q / Open 0.94242 [0.88992,0.98906] 15/20 but / 3+2 0.97279
[0.92824,1.04965] 12/20 fails confirmation. Stop the helper arm.

## 17. Replication in the second half before data

Use windows 6..11 for the first time for the frozen slot allocation.
These streams were previously used in steps 10 and 11 with different
routes. Keep the section 14 test, 20 rounds and resource gates exactly,
CPU 0,2,4, fresh order seed 171931. Compare to same-policy 3+2 and
Open with three workers, and repeat the entire 2+2 vs 3+1 contrast
using Open through the stream instead of the pool, in the same binary.
The latter is a control, with the stream's own scan overhead and thread
plan, not a claim of equal thread counts between the two architectures.
Report both interactions. No attribution to the pool if it does not
independently beat the matched worker and copier Open controls by 5%
with the same interval, wins and costs. No change to the gate or policy,
no attempt to vary an API caller's requested thread count. Stop this
family after the replication.

replicate.tsv. 3+1 / 2+2 1.06050 [0.96038,1.10191], 7/20 without
advice. With advice 0.81541 [0.77044,0.88379], 16/20, CPU 0.94911,
RSS 1.00779. Interaction 0.73309 [0.70366,0.90283], 17/20. Pass.
At 3+1, faults drop from 31,911 to 7,020.5 and median summed system
CPU from 123.03 to 72.09 ms. At 2+2 they also drop but the paired
wall ratio is 1.00502. The same change in Open has interaction 0.93494
[0.81765,1.08455], 12/20. With equal hinted 3+1, pool / stream
0.90644 [0.86115,0.99341] 14/20, CPU 0.95041, RSS 0.97734 clears
the screen narrowly. Against hinted 3+2 in the pool and the stream,
0.99126/0.99328, CPU 0.92364/0.94422, RSS 0.97262/0.95625.
No speed claim vs either 3+2 reference. No general allocator,
thread-count or i9 conclusion. Stop the family as planned.

stress.txt. The original assembler and #3429 tests, compiled in a
separate copy with both queue policies fixed for the life of the test
process, give 13 passes per policy and one ignored optional test for
registered corpora. The tiny test with miri in its name ran natively.
No Miri claim. The failed send still owns exactly the carved piece,
which the submitter writes before advancing. No unsafe block changes.

Post-hoc sensitivity only: resample a shuffled order and its reverse
together, check the signs separately for each order, and compare the
two interactions directly in the same rounds. This cannot advance an
arm that failed its rule. It can expose a fragile attribution.

sensitivity.txt. Grouping adjacent rounds leaves the upper endpoints
for the pool interaction at 0.93295, 0.85063 and 0.90283. Replication
interaction by order 0.73309 and 0.74348. In that same grid the
median within-round ratio of the pool interaction to the Open one
is 0.85679 [0.66684,0.95437]. This is a diagnostic, downstream of the
screen choices and unadjusted for trying multiple constructions.

## 18. Single-route images for the earlier guard risk before data

Close the outstanding section 11 image question, independent of the
closed page/slot family. Link a separate LTO main for each of three
unaltered step 10 library calls. Keep the frozen selector constants,
stock library and shipped assembly policy, ordinary allocation only.
Remove runtime mode selection and exclude uncalled diagnostic routes.
Use 24 balanced pairs on each flagged guard with standalone prefix
and standalone stock. Require the same refusal and no wall or CPU
excess over 5% on any of the three to clear this particular check.
No earlier risk or authority changes. On the complete pinned joined
12-stream input also check whole Vec latency through return at 3,
12 rounds with stock, prefix and Open each behind its own single-route
main. Same 3 CPUs, order seed 151909, no overlap with any other test.
This is a sensitivity check with reused data. Require <=0.90 wall
and >=9 wins, upper paired endpoint below one, CPU <=1.02 and RSS
<=1.03 vs stock. Report Open separately. No more design or performance
trials after this check. Preserve all raw runs, including misses.

slim-summary.txt. Three guards all decline. Refusal wall ratios
1.02459, 1.01790, 1.01051 and CPU 0.99630, 0.99955, 1.01888 meet
the separate image rule. Runs still has a wide interval reaching
1.17656. No claim of noninferiority. Joined 209,700,196 bytes,
12/12 accepted. Prefix / stock wall 0.68174 [0.62056,0.80059] 11/12,
CPU 0.73010, RSS 0.84351. Prefix / matched Open 0.88962
[0.83157,0.98064] 10/12, CPU 0.94490, RSS 0.97341. This last
sensitivity result is promising but separate from the failed primary
attribution. No further tuning. Verify actual candidate-list equality
across the prefix and stripe seams and late-error fallback for large
independently constructed inputs in the unmodified step 10 overlay.

## Verification after the last comparison

Replayed the generated Rust source of all 32 staged builds including
stock and diagnostic images. Each matches the original staged files.
The unmodified production tree was never edited. The image audit
recovers 2,006 Vec timing rows and 114 separate full byte comparisons,
184,395,442,513 decoded bytes including the checks. Work stayed within
the initial 2,500 full-corpus equivalent budget. The serial joined
grids perform a byte check once per image before the timing sequence,
not once per measured pair. Individual-window screens compare the
driver fold within each round. Full correctness checks are separate.

Additional tests compare the retained prefix and the redundant scan
to a single-worker finder across all 32 probe distances at each seam,
and exact levels, data, errors and fallbacks on independent large
streams. All pass. Native staged tests on CPUs 0,2,4 give 267 passes
and 7 ignored. Unrestricted, the existing topology test sees 5 cores
but Rust budgets 4 CPUs. The same assertion at src/parallel.rs:7052
fails in the separately built stock tree and passes pinned in both.
No tests disabled or rewritten to handle it. See library-tests.txt.
Both forced splice schedules match on 243,187 prefixes apiece in each
of cutboth and cutblend. No such variant was promoted into the Vec
experiments. The separate i9 allocator-only x4 investigation is outside
this result. The #3429 receipt now has its independent verdict in #3474.
