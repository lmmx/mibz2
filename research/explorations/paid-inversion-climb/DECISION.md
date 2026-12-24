# Decision note: paid inversion climb (explore--paid-inversion-climb)

Closed 2026-12-24 on the owner's instruction to conclude. Hold `explore--paid-inversion-climb` (session
3c4e87b80f87); checkpoint branch `claude/kind-davinci-g6kqat`; decoder pin `10ffe9de12b6` (release 0.5.35, route
10t_direct). Units throughout: **x1 ms** = charged decoder CPU over the 233 Open blocks of `corpora/wikidata.bz2`;
**wall** = the measured fresh `decode_parallel` call on Wikidata x4 at ten workers on the i9 (135.9 ms, 6.1 GB/s;
10 GB/s is 83.9 ms). The materiality bar, frozen for the whole campaign, is **10.58 ms x1** (3% of the call).
Search effort, charged CPU and wall time are kept apart: no body in this note has a measured wall time.

## 1. Decision

**No examined body clears the frozen bar, and the campaign ends without a production change or an acceptance
handoff.** 55 candidate bodies were priced build-free (synth/MANIFEST.md); every one its inventor kept above the bar
was independently checked; none was shortlisted. The one body admitted to the native lane, class-split page
spelling (CSP), built exact and memory-safe and passed an independent review, then **failed the frozen screen
(STOP)**: tier-L kernel ratio 0.9717 [0.9483, 0.9957] (default layout) and 0.9847 [0.9659, 1.0040] (jcc32) on x1,
held-out points 0.9719 and 0.9794, against at most 0.845-0.916 needed. That projects to 1.0-3.6 ms x1 at the recorded
VM-to-i9 transfers (at most 8.81 at full transfer and the favourable interval end), below 10.58. The cause is
measured: the finish is 3.7-4.7% faster on x1 (7.7-8.3% held-out), but the per-hop class-table load and the
capture-time class tables make the chase 4.5-7.1% slower on x1 (13-15% held-out), +1.9-2.0 VM ms a pass against
the 0.72 ms x1 the check priced, taking back 42-48% of the finish saving (native/csp/SCREEN.md s6).

The route-level conclusion stands after every outstanding check: 10 GB/s on 10t_direct at ten workers with fresh
contiguous output is not reachable by any stack of the examined bodies at measured prices (section 5, first row,
verified by three independent lenses). The last checks that bore on it (ClaimDead CD1 and CD2, role-affine order)
are STOPs and leave it unchanged; CD2 bears only on the traffic floor, through an unmeasured premise (handoff H1).
Fresh contiguous output semantics were kept throughout; reused output is an owner decision, not assumed.

What the campaign does **not** show: that 10 GB/s is impossible for an exact bzip2 decoder with fresh contiguous
output. Every STOP below is scoped to the bodies examined (45 round-1 candidates in 14 cells and seed mechanisms,
priced against measured 0.5.35 prices) and names the binding cost and the reopen condition. Families were closed at
their *examined* floors (instruction forms, representations and construction routes on record); a body that changes
what a family computes is not covered by its STOP.

## 2. Corrected cost map (supersedes the stage model where they differ)

| quantity | value | source |
|---|---|---|
| measured call, CPU / wall | 329.4 ms x1 at 135.9 ms wall; kernel 59.2 ms x1 (stage model 352.677 is 23 ms high) | bundle 6239a09c (contended-first-touch) |
| scan+huffman | 37.9-39.2 (not 41.586); shipped kernel 2.033 symbols a lookup | INV1/huffman.md |
| mtf | 32.5, issue-bound (31.62 fused slots a literal) | INV1/mtf.md |
| pass1 / arena / seal | 34.5 / 9.8 / 10.8 | map/prices.md |
| eliminate | 18.2-24.6 (not 32.666; BM8 ships) | vocab/prices.md |
| wire | 20.42 measured scalar (not the 13.312 paper discount); +7.63 of it backend stall on the cold Links tail | vocab/prices.md |
| chase | about 29.2 (not 42.644; twelve lanes ship) | vocab/prices.md |
| spelling in-loop work | 31.5 (24.86 M short codes at 2.98 cycles, 1.708 M LONG visits at 46.8) of spell+check 127.8 | INV1/spelling.md, i9 PMU readback |
| first touch in situ | 70.2 (218,452 faults x 5,308 cycles = 59.2 kernel, + 11.0 fresh-line user work); output pages about 55.0 | verify-accounting |
| fault-traffic coupling | +65-158 cycles a fault per GB/s of DRAM traffic (micro; transfer to the call UNKNOWN) | composition cell |
| DRAM traffic | 4.121 B/B (reads 1.80, writes 2.31) at 25.45 GB/s = 75.1% of 33.9; floor 1.407; **induced 2.709 B/B (65.7%)**: per-worker scratch evicted by the output stream and refetched every block | b-seed-sys-output-l3-evict.md (E2) |
| E2 cap | any traffic-neutral body or stack is capped at 102.0 ms wall (8.23 GB/s); 10 GB/s needs <= 3.39 B/B (2.88 at 85%) | E2 |
| fresh-output path | about 120 model ms x1 (37%): first touch, CRC, RLE1, stores; untouched by every inversion body examined | composition cell |
| held-out call | x1.652-1.672 the x4 call a byte; user CPU x1.78-1.82 | bundle 4cc6dcbb |
| conversion | 0.385 ms wall per model ms x1 (anchor), 0.4126 per real ms x1 | verify-accounting |
| composition factor c | robust ~0.88 (two builds); 4-9-body stacks median 0.712; super-additive pairs 1.22-1.44 only on one shared resource; never measured on 10t_direct | verify-factor-heldout |
| single-body realisation | #3940 realised 1.16-1.29x its checked 21.0 on the call (`api_s`), not 0.67x (that read the process wall) | verify-accounting |
| visit free oracle | 42.9 (38.1 net), deleting every visit | verify-accounting |

## 3. Calibration (rule 8: no native build before the screen rejects #4010's phantom)

| control | required | single pricer | checked | result |
|---|---|---|---|---|
| C1 #4010 twin copies (bookkeeping measured 71.7 against 17.6 allowed) | rejected, bookkeeping within 2x | rejected, bookkeeping 29.44 (0.41x: fails) | rejected, 55.56 / 52.45 (0.73-0.78x) | PASS at the checked stage |
| C2 #3940 front ranks (measured gain) | not rejected | kept | kept, saving 20.0-21.6 | PASS |
| C3 #3993 ordered phrase column | rejected | rejected | rejected | PASS |

Consequences adopted: only checked prices admit a native build; checked bookkeeping on copy/skip bodies is read with
a 1.3x margin; price both sides of a copy/skip body with free bookkeeping first (the structural pre-filter). The
"0.67x realisation factor" first quoted here was withdrawn (process-wall misread). Workers never saw a control's
outcome. Files: synth/CAL/.

## 4. Surviving ideas

No body survives as a standalone claim. What remains useful, each with its evidence class:

- **Measured, exact, sub-bar: CSP** (native/csp/). Patch `cand_kernel.py` (sha256 e8fa2dbd...), binaries
  98bdbd3f... / 803f37bc..., exact on all 233 x1 and 1,001 held-out blocks and on every forced fallback; projected
  1.0-3.6 ms x1. Worth keeping only as a measured composition element, or as the base for a cheaper class lookup
  (the screen does not separate the 128 KiB `pi` table from the capture-time tables; REVIEW.md N1).
- **Checked, exact, sub-bar composition elements** (each below the bar alone; the smaller of inventor and checker):
  pre-paired literals on the chain fold 10.4 / 2.6; one-YMM MTF recency head (lane swap) 3.81 / 1.5; S2 class tape
  in the shipped loop 3.0 / 1.2 (its check: 4.53 / 2.49); OM2 late page-tape buffer 1.66 / 1.09 (unchecked, below
  the bar by its inventor's ceiling); the exact-chain fold's count cut (-20% elimination steps, -18% bands), whose
  free-fold value 9.06-9.79 is the ceiling of any fold body. None has a measured composition factor on 10t_direct.
- **Structural facts for the next vocabulary** (each with a reproducible witness): 95% of the per-worker scratch
  (about 1.51 MB a block) is stored before it is read (feed-feed-scratch-residency.md); the resume-offset
  recurrence of section 6 (40,000 / 40,000 steps); 81.8% of exact-tower levels lie beyond 32 KiB of links from
  the level before; held-out blocks never repeat a code-length vector (0 / 1,962).
- **Corrected prices and calibration** (sections 2-3, vocab/prices.md): the durable product of the campaign. One new
  pricing error from the native screen is recorded in vocab/lessons-R1.md: capture-time tables and a per-hop table
  load were priced at 0.72 ms x1 and measured at +1.9-2.0 VM ms a pass on x1 (+6.6-7.3 held-out).

## 5. Scoped STOPs (binding cost; what would reopen it)

| family | examined | best ceiling | binding cost | not covered |
|---|---|---|---|---|
| route: 10 GB/s on 10t_direct, ten workers, fresh contiguous output | every examined family stacked at its ceiling | stack 103.3-117.8 model ms x1 at ceilings -> 8.2-9.9 GB/s, then E2's 8.23 cap | FT + MEM + SHARE; E2 | (a) a visit body >= 75-97 ms net; (b) a measured direct stack c >= 1.05-1.15 with a traffic cut >= 0.73 B/B; (c) reused output (owner); (d) page size or SMT first-touch helpers (owner). Verified by three lenses: synth/C/w-route-stop--verify-*.md |
| inverse MTF/RLE2 | AVX2 bodies of the shipped form | 8.53 | issue slots (slot floor) | a body that stops computing ranks per literal (e.g. a joint front beyond #3940's hold) |
| Huffman single bodies | lookup-table and magic-scan forms | 2.7 | 2.03 symbols a lookup already | multi-stream or format-level changes |
| joint front (beyond #3940) | co-issued decode+queue, two-loop levers | 11.1 checked / 0.7 realistic (FJ1 refuted) | inexact as stated; issue width | #3940 itself (another session's hold) |
| induction / elimination | predicated steps (PES-W refuted: stale cached head), single bodies | 8.69 | proved step floor r2_E plus mispredicts | a different first-return construction |
| bands / seal | pre-paired literals (exact; STOP 2.96 / -1.39), on the chain fold (sub-bar 10.4 / 2.6) | 10.4 | arena build cost | - |
| chain fold (exact, -20% steps, -18% bands) | node build, paired gap, merge pass | checked 8.62-10.64 / 1.74-4.18; free fold 9.06-9.79 | per-strip guard mispredicts; dirtied tile directory (RFO+writeback) | a near-free fold |
| wiring | aliased Links (refuted: fallback liveness), dst-order wiring | 6.34 | Runs live until capture can refuse | aliasing after moving the refusal earlier |
| rope / join-log / copy deferral | rope joins, join-log replay V4 | 5.49 / 5.19 checked | equal-length every-step sequence | - |
| forest-compressed lane walk | FCLW2 | 27.26 / -1.38 | kid-forest cycles (186/4,476 small blocks, periodic LIMIT-16); 5.06 ms of uncharged work | a terminating cycle-safe construction |
| co-scheduling into the chase | Huffman or MTF of the next block in the chase | 7.8 / -6.8 | ROB span, not idle issue slots | - |
| output eviction (E1 EvictOutput) | paced CLFLUSHOPT after tile CRC | 17.24 / -1.86 checked | credit unpriced; 6.22 ms of the credited excess is extra instructions at ten threads; the 8-vs-10-thread cell contradicts the cache model | an i9 oracle (handoff H2) |
| shared-L3 schedule (role-affine order OM1) | four finishers, six planners, a 24-block window | 9.36 / 5.0 checked | credit base 19.13 CPI-type, not 25.96 (6.22 ms is extra instructions); implied 9.7-14.3 cycles a removed line against about 3 measured; model contradicted out of sample (+32% measured against -37% predicted at 8 workers) | handoffs H2, H3 |
| dead-line claim (ClaimDead CD1, CD2) | no-RFO fast-string claim of write-first scratch | CD1 9.06 / 1.54; CD2 12.58 / -1.4 checked | the claim only acts where `record()` has not already zero-filled; implied 20-37 cycles a removed line; every added region loses CPU at realistic prices; the user-mode no-RFO premise is unmeasured | handoff H1 (traffic floor only: CD2 could lower E2's floor to 82.0 ms at its corrected ceiling, not reopen the route) |
| cross-block reuse | content-keyed tables | 4.94 | x4 phantom: 0/1,398 x1 and 0/1,962 held-out vectors repeat | - |
| format invariants | RLE1, used-byte map, selectors, CRCs | 8.28 | each invariant's work is small | - |
| alternative algebras | Lyndon/bijective, cycle leaders, exit-map, S-adic level 2, batch | 7.16 (every new band free) | per-band construction, type-branch Bayes floor | - |
| identifier sector | visit removal, Pass-1 pair, 16-entry MTF head | 1.95 | slot floor and gate flips | - |
| held-out-specific | class transfer | 0.42 | every held-out capture in #3940's within_cap band | owner-closed cap widening |

## 6. The strongest genuinely open premise

Chosen by a build-free panel of three independent lenses (structure, cost model, adversary) and one synthesis
(synth/workflow/pic-open-premise.js, run wf_e7adf7eb-754), whose numbers were re-run from the repository.

**Resume ranks are bought by walking.** Outside the exits of exact towers of width at least 2, no exact construction
from a block's L column and origPtr yields the rank at which the walk resumes after a skipped stretch (an LZ77
phrase end, a strand-bundle end or a contracted level) for less than the value of the visits it skips.

- *Why it is the right premise.* For a copy of length l with T[i..i+l) = T[j..j+l), the offset
  d_k = ISA[j+k] - ISA[i+k] obeys d_{k+1} = d_k + sgn(d_k) * #{rows strictly between the strands' next rows whose L
  byte is not T[i+k]}, and the walk resumes at psi(ISA[i+l-1] + d_{l-1}). This follows from LF being a stable
  counting sort (`lf_val_eq_count`, research/lean-bwt BWT.lean:85; `lf_lt_lf_iff`, :61); it is argued, not
  Lean-checked, and holds on 40,000 of 40,000 capture steps (`synth/C/scripts/premise_delta_check.py`). Inside an
  exact tower d is constant (`lf_const_run_translate`, BWT.lean:140).
- *What is known.* Lean proves only order-free totals (`spelledLength_eq`, Cost.lean:536; `dictCRC_homomorphic`,
  BigLeaps.lean:272) and contraction exactness (`firstReturn_subset_two`, FirstReturn.lean:180); nothing bounds rank
  production or memory accesses. The dependent-access form of the currency law is false as mathematics (one LF level
  composes with any array in one sequential pass); it holds only on price. Every built producer lost: twin-copy
  bookkeeping 3.213x the chase, sibling spans 3.38x, revisit copies 37.7x; resumable cover stops at 36.67% (k = 2).
  The census (`synth/C/scripts/premise_tower_locality.py`) puts 81.8% of exact-tower levels more than 32 KiB of
  links from the level before (85.4% held-out dev), so capped all-width contraction nets at most 18.1-21.3 ms x1
  even with free bands at 2.6 ns a visit.
- *What it decides.* At realistic incumbents the route needs a visit body of 94-122 ms x1 (above the 42.9 oracle),
  so no outcome reopens the route there. At the every-family-at-ceiling corner it needs 23.7-25.6 at c = 0.880,
  reachable only through copies whose resume ranks cost far less than any measured design. A producer at no more
  than 5.5 ns a phrase (z = 4.93 M phrases on x1) reopens the copy family (oracle about 37.8 ms x1) at the bar; at
  2.5-2.9 ns copies alone meet the corner, which still needs E2's 0.73 B/B cut and a direct c of 1.05-1.15. If it
  fails, the u16 tape and the deferred Plan/Finish split become optional rather than structural.
- *Cheapest decisive test (build-free).* Run the recurrence along the greedy LZ77 parse of the 16 captures; count
  steps whose window leaves the source's own 64 B line of links (each a fresh scattered read at the twelve-lane hop
  price, 0.98-1.10 ns); price one log write a visit plus those reads plus one resume hop a phrase. Above 12.2-14.1
  ms x1 the corner's visit leg is closed; under 27.2 ms x1 the copy family earns a tier-L kernel replay. A parallel
  proof attempt: a cell-probe adversary that flips one window byte, keeping the BWT valid, to change d.

Runners-up, one line each (the first is the strongest open premise overall, a measurement rather than mathematics):
- *Traffic floor:* no exact body cuts 0.73 B/B or more, so E2 caps every traffic-neutral stack at 8.23 GB/s; rests on
  the unmeasured user-mode no-RFO claim and a cache model that failed out of sample. Decisive: H1, then #3936's run.
- *Visit value:* 2.17 ns a removed visit holds only if spelling's ~52-58 ms x1 remainder scales with bytes; at
  2.8-3.0 ns contraction alone meets the corner. Decisive: #3878's literal-pair arm on fresh 10t_direct.
- *Composition on the target route:* c is measured only on par_fused (0.88); reopen (b) needs 1.05-1.15 on direct.
  Decisive: worker-kernel-stack arms singly and stacked on fresh 10t_direct, or H4.
- *Hidden Finish compute:* the 42.9 oracle treats 14.8 ms x1 of Finish compute as hidden behind memory at ten
  workers, while class-split spelling is priced as if its Finish saving reaches the wall. Decisive: a paired toggle of
  a Finish-only body on fresh 10t_direct, reading `api_s` and spelling cycles.
- *Fault-cost coupling and the DRAM roofline* (hardware): whether 65-158 cycles a fault per GB/s holds inside the
  call, and whether this mix sustains more than 0.87 of 33.9 GB/s; either inverts the ranking toward traffic first.
- *Structural live state:* the minimum walk state plus one output block is 14.0-15.8 MiB at ten workers on x1 against
  a 20 MiB L3 (17.6-20.7 held-out), so induced traffic is a layout limit on x1; decisive: H3.

## 7. Handoffs (exact; nothing requested during the campaign)

Recorded for an eligible later session; none was requested, and every i9 item needs the normal workstation queue.

- **H1 (i9 micro, decides the traffic-floor premise).** One added arm in the existing contended-first-touch W = 10
  micro (bundle 6239a09c): populated pages, a user-mode `rep stosb` of each 4 KiB page (and a 64 KiB variant)
  immediately before the same copies, at W = 1 and W = 10, reading IMC bytes and user cycles a page. Kill the
  ClaimDead traffic form if reads exceed 1.1 KiB a page or the claim costs more than 0.68 ns a line at W = 10
  (synth/C/feed-feed-scratch-residency--2--check.md). Only the kernel's CPL0 `clear_page` is measured today
  (0.731-0.786 of reads avoided, never 1.0).
- **H2 (i9, decides every output-residency body at once).** A 10t_direct x4 arm with stage counters and IMC in which
  Finish spells each block into a 64 KiB per-worker ring that keeps the CRC fold and discards the output
  (non-exact, measurement only), against shipped. Kill condition: if mtf, pass1, induction, wiring and chase fall by
  less than about 207 M cycles x4 (10.58 ms x1) plus the flush cost, no output-residency body (EvictOutput, NT
  emission, smaller destinations, role-affine order) can clear the bar (synth/C/b-seed-sys-output-l3-evict--1--check.md s7).
- **H3 (i9, validates the shared-L3 capacity model out of sample).** Rerun the contended-first-touch in-situ cell at 8
  threads without core pinning, with IMC and per-stage cycles: the model predicts induced reads 1,282 -> about 810 KB
  a block; above about 1,100 the live-set mechanism behind role-affine order and EvictOutput is dead. First read
  #3936's queued `bench-output-residency-i9` result, which needs no new spend (synth/INV1/output-memory--1--check.md).
- **H4 (i9, measures c on the direct route).** EvictOutput x #3940 2x2 with the IMC and cycles groups of the
  contended-first-touch harness: one run measures a direct-route stack composition factor, the DRAM-rate coupling of
  the fault cost at lower traffic and Pass-1 interference (synth/C/w-feed-w-composition.md).
- **Owner decisions (Louis), with the evidence in README.md "Pending owner decisions":** (c) decoding into reused
  output memory, which changes the fresh objective; (d) the fresh output's page size (16-64 KiB folios PRICED
  27.9-47.9 ms x1; 2 MiB owned 17.9-34.9; the i9 runs mTHP never under the 4 KiB contract #3906) and first-touch
  helpers on the idle SMT siblings (PRICED 42.0-53.5 ms x1). Neither (d) lever reopens 10 GB/s alone.
- **Class-split page spelling: no acceptance handoff.** It failed the frozen screen (native/csp/SCREEN.md s6), so
  nothing goes to the exploratory or adoption gates. Its patch, binary hashes, logs and exact replay commands
  (SCREEN.md s3, BUILD.md, REVIEW.md) stay in native/csp/ for any later composition experiment. A production port
  would still need B5 review of the 27 new unsafe sites BUILD.md lists. Harness hazard for any later native lane:
  trees sharing one cargo target directory can silently produce the other tree's binary; touch the sources, require
  the `Compiling` line and check that the binary hash differs from ref's (REVIEW.md H1).

## 8. Reproduction

- Branch `claude/kind-davinci-g6kqat` (the hold's registered checkpoint); everything below is under
  `research/explorations/paid-inversion-climb/`. Decoder pin `10ffe9de12b6`; captures `captures/MANIFEST.json`.
- Round-1 results: `synth/MANIFEST.md` (regenerate with `synth/workflow/manifest.py`), cell files `synth/INV1/`,
  seed and feed files `synth/C/`, every candidate's witness command in its file, scripts `synth/C/scripts/`.
- Prices and lessons: `vocab/prices.md` (read the correction sections), `vocab/lessons-R1.md`.
- Calibration: `synth/CAL/`. Route verification: `synth/C/w-route-stop--verify-*.md`.
- Workflows (resumable, build-free): `synth/workflow/pic-climb.js`, `pic-route-stop-verify.js`,
  `pic-native.js`, `pic-round2.js` (round 2 was cancelled at launch: `synth/R02/CANCELLED.md`).
- Native lane: `native/README.md`, `native/csp/` (BUILD.md, REVIEW.md, SCREEN.md; rerun the screen with SCREEN.md s3).

## 9. Cancelled and unfinished work

- Round 2 (synth/workflow/pic-round2.js) was cancelled about two minutes after launch on the owner's instruction;
  its seven planners had written only skeletons (synth/R02/CANCELLED.md). Nothing was priced.
- Climb instance b was stopped with two seed inventors in flight (wire-run contraction, phrase-copy spelling):
  untested skeletons, recorded as such.
- Climb instance a was stopped once its two decisive checks (class-split spelling, role-affine order) returned. In
  flight and discarded: a refinement of a graph-contraction survivor, two redirect seed tasks that would have
  returned duplicate STOPs, the feeder, and the check of OM2 LateBuffer (inventor ceiling 1.66, below the bar, so
  unchecked by design). The ClaimDead checks it had started were rerun to completion separately
  (synth/workflow/pic-claimdead-checks.js).
- Not attempted: native builds of any other body (none earned one), whole-call screens, i9 runs.
- Workflows of this conclusion: `synth/workflow/pic-claimdead-checks.js`, `pic-open-premise.js`, `pic-native.js`.
