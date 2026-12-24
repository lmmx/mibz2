# seed-words-rankcut-level-composition: covered elsewhere

Status: COMPLETE for climb instance a (principal redirect, 2026-12-24). Verdict: STOP here as a duplicate; no further invention or pricing belongs in this file. This seed pick is constructed, priced and independently checked by climb instance b as task seed-words-rankcut-level-composition: synth/C/b-seed-words-rankcut-level-composition.md and its --k--check.md files (ranking synth/RANK-b.md, pool synth/pool-b.jsonl). An instance-a inventor reaching this file returns one candidate with verdict stop, key seed-words-rankcut-level-composition-covered-by-b, and this path as its witness.

## Reproduction of instance b's binding bound (instance a, 2026-12-24; reproduction only, no new body or price)

Run from `synth/C/scripts/` (Python 3 + numpy, captures per `../../../captures/MANIFEST.json`, decoder pin `10ffe9de12b6`).
Both outputs were rewritten byte-identical to the committed `out/rlc_census.json` and `out/fclw2_adv_price.json`.

- `python3 rlc_census.py` (3.6 s): x1 flat cells 162,067 against #4010 compositions 30,650 = **5.29x**, held-out
  168,584 / 32,546 = **5.18x**, above the seed's pre-registered 3x kill line before discovery, order or words are
  charged. Strips in one strip-level SCC: 16,186 of 21,957 x1 (73.7%), 14,017 of 24,469 held-out (57.3%). Bands 27,235 =
  production 27,235; shipped steps 84,488.
- `python3 fclw2_adv_price.py` (<1 s): the surviving representation FCLW2 at checked prices costs floor 17.93 /
  realistic 43.36 ms x1, ceiling 27.26, realistic saving -4.58 / -1.38 / +1.82 (low / mid / high replaced price);
  held-out -4.2 ns a strip (-3.16 ms x1-equivalent).

Scope: this STOP covers the bodies of this seed pick (flat rank-cut level composition, BSP nested composition, FCLW2 at
checked prices). It is not an impossibility statement for Strips->Bands. The open premise, owned by b's lineage, is
whether FCLW2's static setup plus bookkeeping (24.1 ms x1 checked) can fall to 12-15 ms through one branch-free merge
(b's check, section 5 next action).
