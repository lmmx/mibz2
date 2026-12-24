# seed-dyn-rope-elim-fused-sealwire: covered elsewhere

Status: COMPLETE for climb instance a (principal redirect, 2026-12-24). Verdict: STOP here as a duplicate; no further invention or pricing belongs in this file. This seed pick is constructed, priced and independently checked by climb instance b as task seed-dyn-rope-elim-fused-sealwire: synth/C/b-seed-dyn-rope-elim-fused-sealwire.md and its --k--check.md files (ranking synth/RANK-b.md, pool synth/pool-b.jsonl). An instance-a inventor reaching this file returns one candidate with verdict stop, key seed-dyn-rope-elim-fused-sealwire-covered-by-b, and this path as its witness.

## Instance-a record (inventor, 2026-12-24)

The redirect stands, and nothing was invented or priced here. The stub above is unchanged since f10c0d257a
(`git diff --quiet f10c0d257a HEAD -- <this file>` exits 0 at HEAD c589f24076). Instance b's records cover the
whole pick, all three placements included:

- **b2 `rope-deferred-joins-3-placements`** (`synth/pool-b.jsonl`, `LEDGER.md:32`): STOP. The best rope body is
  V3, the memoised seal: ceiling 5.49 and estimate -3.24 ms x1 (5.07 and -4.29 held out). Any deferral of the
  1,647,746 joins saves at most G_copy 7.44 + F_fwd 3.45 - 1,647,746 x 1.08 ns = **9.11 ms x1 (9.47 held out)**,
  below the 10.58 bar. Every join is reachable from a final band word (0 unreferenced joins, 16/16 captures),
  and each deferred join costs at least a node store, one visit and one memo or copy store.
- **b12 `join-log-replay-V4`** (`LEDGER.md:42`, `b-seed-dyn-rope-elim-fused-sealwire--2--check.md`): checker STOP.
  Ceiling 5.19 and estimate -2.45 x1 (4.83 and -3.58 held out). Its absolute bound is 10.05 x1 and 10.40 held out.
- **Placement (1)** adds only the fused seal+wire band loop. That loop's own saving belongs to SealWireFused,
  which the seed triage put below the bar at about 7.6 (`LEDGER.md:14`). Every rope body's realistic increment is
  negative, so the fused placement is a recombination that does no better than SealWireFused alone.

**Witness reproduced.** `python3 synth/C/scripts/rope_dup_check.py [OUTDIR]` takes about 3 s. It reruns b's
`rope_elim.py` (sha256 800698080a62...) and `rope_price.py` (a3648f1f00e2...) with every output redirected to OUTDIR,
then asserts that both regenerated JSON files equal the committed `out/rope_elim.json` and `out/rope_price.json`.
Both are equal; the summary is in `synth/C/scripts/out/rope_dup_check.txt`. Production matches on 8/8 x1 blocks,
exactness holds on 16/16 captures, the any-deferral bound is 9.109 x1 and 9.467 held out, and V3 is 5.494 / -3.236.
