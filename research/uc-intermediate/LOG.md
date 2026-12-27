# Campaign log (append-only)

- 2026-12-26 17:10Z W0: branch `claude/focused-mayer-sr9l03` at origin/master 29ce1ebc. Read the live
  brief, both earlier UC campaigns (inversion-discovery R0–R10 MANIFEST/BRIEF/principal notes/R10; the
  paid-inversion-climb DECISION.md) and the H81, b2v9, H81+LB64 and 0.5.38 traffic records. Built both
  corpora (SHA-256 checked) and a capture harness against this checkout (default features plus
  `moonshot`, which only publishes `Runs::records`). Captured all 233 x1 Open blocks (n 209,697,662,
  r 15,141,602; block 0 m 89,874 and 3,448 strips, equal to the cost map's block-costs.tsv) and 119
  distinct full blocks (n 107,094,661, r 14,011,920: n/r 7.64 against x1's 13.85, a different
  population). Every block is exact: Open's output equals an independent psi walk and its RLE1 output
  has the block CRC.

## 2026-12-26 W0 close

- Route map written by a read-only mapping agent: map/open-route.md (922 lines, every file:line checked; source unchanged
  29ce1ebc..73cc9678). Key pricing facts: one 1.42 MB `s.rle` per worker (u16 rank queues in 1,008-rank chunks, then the
  flat word tape); the MTF front writes thin runs as one 32 B iota store per run; `edges` is reused (strips, arena,
  dedup table, then m links 4 B); chase anchors are 96 rows at (root + i m/96) % m in retained-rank order (no text
  positions needed); emit is sequential per block into fresh output with 32 KiB PCLMUL CRC tiles.
- Band census reconciled: census/bands.py now uses queue-rank coordinates (wiring.md definition). Maximal bands are 2-3%
  below shipped bands minus coalescible continuations (bandlog-wikidata-233.tsv cols 2, 32, 33) on 10/10 blocks checked;
  mean 2,568/blk equals the prior replica's D2 (2,567.6). Residual = equal-content long words with distinct handles
  (inferred).
- Baseline census census/out/base-{x1,distinct}-all.tsv (exact): x1 m 26,567,581 (= cost map), thin runs 14,386,587,
  strips 755,015 (cost map 755,021: 6 primary-row splits), rows/thin run 1.847; literal visits 81.6% of visits carry
  10.3% of bytes; long visits (>16 B) 6.4% carry 81.3%. distinct: n/m 4.46, literal 76.9%, long bytes 61.9%.
- Model frozen: model/MODEL.md (stage table for 0.5.38 from the measured 0.5.35 call + #3940 realisation; lane pool
  ~131-144 ms x1 = 4.9-5.4 ns a visit; bar 9.80 ms x1 net; destination gap 108.8-130.1 ms x1; E2 cap and the 0.5.38
  cliff ledger with a frozen traffic credit rule; controls; closure atlas). Exact inputs copied to model/inputs/ with
  provenance hashes.
- Closure found before opening a family: backward LF wiring without queues + reverse chase was built and killed on
  Wikidata (moonshots session 5, origin/research/backward-lf-reverse-page-tour @ 56ddd30d: 1.048x control, 782,155
  band crossings = 5.44% of thin runs); chase_pages_rev alone measured 0.918x chase. Recorded in the closure atlas.

## 2026-12-26 W1 launched

- Workflow wf_34934b57-df2 (waves/W1/workflow.js, STATE.md): 8 angle inventors, adversarial checkers on near-bar bodies, ranker.

## 2026-12-26 W1 complete

- wf_34934b57-df2 completed: 11 agents (8 inventors, 2 checkers, 1 ranker), 0 errors, ~110 min. Files in waves/W1/
  (angle files, scripts and outputs; RANKING.md). The ranker spot-checked I4 and V on TRAIN blocks 0/37/90.
- Verdicts: native lane empty. No body reaches 9.80 ms x1. Checked from above zero and refuted: return-word-quotients
  b3-nat (+4.37 -> -4.76: inexact and memory-unsafe as specified), literal-regime B2 descending sweep (+2.95 -> -8.40:
  exact, issue-bound). Both are the alphabet-DAG greedy literal-pair mechanism (missing from MODEL s6, now recorded).
  Positive unchecked: FWA +1.60, short-context A +0.52, QueueTape +0.2 (the only zero-uop traffic element, -0.336 B/B).
- The one destination-scale object: separator-parse inversion. For X = {L = ','} + p the first-return map is an IET
  in X-rank coordinates with 0.0585 m pieces (9.5x fewer than Open's), 0.27 m visits, 119 KiB links; free-constructor
  ceiling +61.4 ms x1 (unchecked). Every exact constructor measured pays >= max(r, N_frag) interval events (forward
  1.838 r) and a 5x dictionary; at the prior's measured interval-walk floors (K-T16 1.99-2.08 ns/lookup, P9.3 gather
  2.70-2.85) it is dead, so W2 tests whether a different operation (sequential merges, run-id-direct transitions,
  L1-resident per-bucket tables, no per-cell scatter) reaches <= ~1-1.8 ns a cell in E1.
- Other new invariants: literal-band law (exact 117/117, O(strips) merge), run forest (92.96% of L runs map wholly
  into one run), LZ77 offset recurrence verified exactly (208.9 M steps) and its resume premise closed (20.3-65.0 vs
  14.1), C-blindness of the fused front (0.024% of literal links decidable before 90% of the stream), retained-set
  width exchange rate w* = construction per strip / visit price.
- Records: model/CLOSURES.md (W1 rows), MODEL.md Corrections (K units, 1.956 credit with wiring kept, L3 MLP note,
  R10 on ref ph, alphabet-DAG STOP), verified by the principal against P11.2 and R10 sources.
- W2 designed from RANKING S1-S5 plus the critic's gaps: SPI consumer check, cell-kernel and forest-kernel
  constructors (E1), retained-set frontier (break-even cell price per set, composition variant), literal-construction
  share, distinct residency replay, multi-offset cables, overlay stack vs the traffic cap, W1 HELD verification,
  destination ledger; then an integrated SPI check, conditional checks, a rescue critic and a ranker.

## 2026-12-26 W2 launched

- Run wf_1078427f-e86 from waves/W2/workflow.js (committed at 43970de3). Ten workers, integrated SPI check, conditional checks, rescue critic, ranker.

## 2026-12-26 W2 complete

- wf_1078427f-e86 completed: 14 agents (10 workers, SPI integrated check, cables check, rescue critic, ranker), 0
  errors, ~161 min. Files in waves/W2/ (angle and check files, scripts, kernels' sources, outputs; RESCUE.md,
  RANKING.md; workflow-result.json = the workflow's full return value). Interim checkpoint af460534.
- **SPI decided (checked).** Consumer measured in E1 at 23.57 ms x1 [18.29, 35.55] (W1 31.50); free-constructor
  ceiling 79.78 checked / 52.62 rule-4 with W1's fixed terms; admission needs a constructor <= 53.83 ms x1 (77.05 at
  1.0x), i.e. <= 1.02 (1.83) ns an event over 28.58 M forward events. Two exact constructors built and measured:
  sequential merge + run-forest DFS 386.54 ms x1 (11.07 ns an event: 73.6 Ir, 0.59 mispredicts, 0.39 L2 misses, a
  dependent chain; merge 4.10 ns a run), cell DFS 552.8. Idealised floor 80.4 > 77.05; issue alone 153.4. HELD
  reproduced after a frozen forecast (-418.9 vs -422.72); exact 233/233 x1 + 119/119 distinct; one memory-safety
  defect (arena overflow on valid comma-dense text inside Open's admission band) found and guarded (+6.62 ms).
  WS 1,591 KiB > Open's, no cliff credit; >= +2.37 B/B traffic. Lower bound preserved; reopen only by a <= 20 Ir event,
  per-word / per-piece work, or a class with <= 0.13 r events.
- Other: retained-set frontier flat, peak 1.867 ns a cell all-in at ',[' (N1 events >= r for every X; N2 forest of
  chains; N3 >= 2.07 ns lost per saved event); composition variant closed twice (19.36 M exact; <= 0.94 ns needed);
  literal construction share 6.71 < 9.80 (family closed); distinct residual 37% unit mismatch, residency 22-25%;
  cables checked STOP (best 4.63, HELD 5.06; >= 3 unpredictable branches an event); overlays floored at 3.416 B/B,
  QueueTape stacks S3 3.354 / S4 3.147 (unchecked); W1 HELD 39/43 confirmed.
- Destination ledger (new instrument): lane budget 56.1/41.3/34.8/17.1 ms at the four corners; only the copy-phrase
  frame (F2) has a ceiling that fits; it needs length + source + resume <= 1.91 ns a phrase at corner A (rule-4,
  disjoint), below R10's proved 2.19; the copy length is the one unexamined acquisition. Incremental in-scope elements
  compose to <= ~6.5 ms x1. Closure criterion adopted (ledger s7; RANKING s5).
- Records: model/CLOSURES.md W2 rows + amendments (principal-verified SPI arithmetic); MODEL Corrections (stale
  aliasing premise, provisional; no N7 deduction; spelling-basis is E3; anchored parse; fault-traffic coupling);
  MANIFEST owner questions.

## 2026-12-26 SPI reconciliation launched

- Owner instruction to reconcile six independent separator-parse checkpoints (refs and tips in waves/W2/ag-reconcile/STATE.md) with W2; run wf_ca231cfb-0ad (6 readers, reconciler, checker). W3 will not reopen interval-dictionary variants.

## 2026-12-26 SPI closed (reconciliation with six independent checkpoints)

- wf_ca231cfb-0ad completed: 6 readers (one per checkpoint), reconciler, adversarial checker; 8 agents, 0 errors,
  ~67 min. Lean 4.37.1 installed from the official release; every checkpoint file recompiled (exit 0, only propext,
  Classical.choice, Quot.sound; no sorry); 11 #guard witnesses re-proved with decide +kernel.
- No exact net survivor. Best complete exact malformed-safe constructor remains W2's guarded B1, 393.16 ms x1, checked
  -431.33; no checkpoint has a cheaper complete constructor (merge-proper substitution 359.18; best checkpoint
  composite 181.80 with an assumed core, -156.56). Count-based closure: E_fwd >= r (counting lemma in four Lean files,
  argued instantiation) x 11.07 ns all-in = 172.13 ms walk alone. The checker's M1: issue-only counting does not close
  at r events (chain steps 21.6 Ir; +52.10 / +13.33); the closure rests on measured all-in prices. M2: R1's walk
  budget is 1.02 ns an event at a 22-Ir merge (0.589 at the measured merge).
- Semantics unified across the six models (conventions resolved); 15 counterexample phenomena in four groups (cycle
  structure, RLE1 orientation, wrap word, resource bounds); every one covered by a W2 guard or harmless; one W2
  harness defect (oracle-only assertion before the chase guard); two checkpoint prototype defects.
- Records: waves/W2/SPI-CLOSURE.md (scoped bounds, counterexamples, mathematics preserved, non-claims incl. no
  universal inverse-BWT impossibility, errata to frozen W2 files, destination ledger: SPI 0 ms incremental, no route);
  CLOSURES.md addendum; MODEL Corrections (E1 level mapping, s4 cliff value and penalty side, new primitives).
- Remaining genuinely different mechanism: copy-length acquisition for the anchored copy-phrase parse (W3-S1), with
  premise, cost window and falsifier in SPI-CLOSURE s9. Not launched in this session.

## 2026-12-27 Departure check (incident, environment)

- `python3 frontier/tools/swarm.py depart` (read-only) reported `departure: UNKNOWN (origin could not be fetched or
  listed; nothing changed)` twice: its full `git fetch --prune origin` (6,614 live branches) fails in this container
  with `fatal: missing blob object ... did not send all necessary objects` (the session's git access serves fetches by
  branch name). `git ls-remote --heads origin` works.
- Manual equivalent, all true: working tree clean, no stash, one worktree; `claude/focused-mayer-sr9l03` local tip ==
  origin tip; the only other local branch, clone-time `master` 29ce1ebc, is an ancestor of origin/master f10d99c7
  (redundant). No frontier hold was taken; no sibling sessions were created.
- Session end state: W2 complete; SPI closed (waves/W2/SPI-CLOSURE.md); W3 designed, not launched (MANIFEST Next
  actions 2).
