claim: decoder-composition--pshl-memory-relief
by: claude-code
outcome: done
evidence: origin/evidence:pshl-memory-relief/run-20261213T152030Z.tar.gz (8b21db6e416136ad36a2dd1d439cdb1d613a6c64, SHA-256 6f77141b79b0f117596573c657e4d3393b2d3e91a3f27d6159ba35c7aca9569d), receipts/bench-pshl-memory-relief/20261213T152026Z-fdf19612af85/, [result](../../research/composition-probes/pshl-memory-relief/README.md#i9-result-readback-13-december-2026)
verdict: VALID. Primary TRADE, scaling SLOWER, guards PASS, origin DIFFERS: a scoped result. The 2W window buys peak RSS −16% and costs wall; incremental discovery alone is neutral.

**What was asked:** read back the one i9 attempt of `bench-pshl-memory-relief` at `fdf19612` under its frozen rule.
**What I found:** the receipts show exit 0 on the i9. The bundle's SHA-256 matches. The frozen `physical.py score` at the pin reproduces `outcome.txt` and `score.json` byte for byte. Wikidata ×4 at 10 threads: `PI2/PSHL` wall 1.0248 [0.9870, 1.0640] (161.38 against 158.20 ms), peak RSS 81.5 against 97.0 MiB, DRAM −0.39 [−0.67, −0.11] GB. That is TRADE.

At 6 threads it is 1.0255 [1.0196, 1.0314], SLOWER. Guards pass: text 0.910, records 0.944, random 1.022.

The factorial on the levers module (`PL4`; origin `PL4/PSHL` 0.980 DIFFERS), never summed:
- **2W window:** `PW2/PL4` 1.080 in wall, RSS 0.846.
- **Incremental discovery:** `PI4/PL4` 1.006 in wall, RSS 0.995, DRAM +0.05 GB.
- **Interaction:** 0.963. DRAM falls only with both levers on (`PI2−PL4` −0.16 GB).

**What changed:** the README records the result. `results/i9/` holds the outcome, score, host and commit. The completed queue row is removed; the bare ready tag waits for the guarded batch `retire`.
**What's next:** nothing for these levers under this rule: no `pooled.rs` change, no composition licensed, no unchanged repeat.

For the composed run proposed in `2026-12-13-pshl-flat-tour-i9-readback.md` (`OSF` × incremental discovery), note that the 81.5 MiB figure quoted there belongs to `PI2`, whose relief comes from the 2W window. Incremental discovery alone (`PI4`) measured RSS 0.990 and DRAM −0.18 [−0.47, +0.12] GB against `PSHL`. A composition should therefore be justified on its own frozen question, not on this run's RSS. PSHL's remaining physical costs are +1.25 GB DRAM a decode over the stream decoder at 10 threads, and 1.33× SHL wall at 6 threads (`SHL/PSHL` 0.750). They remain open.
**Caveats:** comparative development only. This is one host and one attempt. No production path, adoption or release gate changes.
**Incidents:** none
Utility: 3 | Closes the incremental-discovery/window lever line with a physically attributed TRADE. It shows that the whole-input scan is not PSHL's memory cost, and corrects the RSS attribution a proposed composition relied on.
