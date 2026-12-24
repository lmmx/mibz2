# seed-words-chainfold-merge-pass: covered elsewhere

Status: COMPLETE for climb instance a (principal redirect, 2026-12-24). Verdict: STOP here as a duplicate; no further invention or pricing belongs in this file. This seed pick is constructed, priced and independently checked by climb instance b as task seed-words-chainfold-nodebuild: synth/C/b-seed-words-chainfold-nodebuild.md and its --k--check.md files (ranking synth/RANK-b.md, pool synth/pool-b.jsonl). An instance-a inventor reaching this file returns one candidate with verdict stop, key seed-words-chainfold-merge-pass-covered-by-b, and this path as its witness.

## Instance-a return (2026-12-24): bound that kills the pick, re-run from the committed witness

Returned one candidate, verdict stop, key `seed-words-chainfold-merge-pass-covered-by-b`. No new body. The pick is b's
placement 1b (b-seed-words-chainfold-nodebuild.md section 4.2), repriced by b's independent checker
(b-seed-words-chainfold-nodebuild--2--check.md). The re-run below is build-free.

- **Witness.** `cd synth/C/scripts && python3 cfpg_price.py`. It reads the committed `out/cfpg_check.json`, the replay of
  8 x1 + 8 dev captures (stock equals production on 12 counters). Re-run on 2026-12-24 with its outputs sent to a scratch
  directory, it reproduced the committed `out/cfpg_price.txt` byte for byte.
- **1b, x1 (PRICED).** The gross saving is 9.37 realistic / 12.25 ceiling:
  - arena 3.09 / 3.62, eliminate 4.34 / 5.03 (BM8 at the corrected 22.4 / 24.6 ns a step), seal 1.24 / 1.75, wire 0.70 /
    1.63 (measured coalescing 3.75 ns a literal band), RLE1 0 / 0.22;
  - bookkeeping charged on all 755,021 strips is 3.95 / 1.82: fill 0.30, probe pass 0.98, compaction pass with `ret_start`
    0.91, head-walk hops 0.41, survivor build mispredicts 0.35, chain words 0.63, first touch 0.16, two intermediate
    streams 0.21;
  - **net 5.42 realistic / 10.42 ceiling.**
- **1b, dev (held-out-like).** **Net 3.31 / 7.09.** Even with every bookkeeping term free, the gross is 6.97 / 8.95.
- **Kill.** Every bookkeeping term is charged at its floor, and the ceiling is still below the 10.58 bar in both regimes.
  - With all bookkeeping free, the realistic gross (9.37 x1, 6.97 dev) and the held-out ceiling (8.95) are still below
    the bar.
  - So no cheaper merge or compaction pass can rescue the pick. Adding P0 (1c on 1b) gives 5.85 / 12.10 x1 but only
    3.93 / 9.11 dev, which is also a STOP in that check.
- **Kept for composition only.**
- **Next action.** None for this pick. The one open lever belongs to b's 1c check: a tier-L kernel replay of the folded
  arena through the shipped BM8, to measure the step time removed.
