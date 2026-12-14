claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: origin/evidence bde03884 release-preflight/20261213T232912Z.tar.gz sha256 093054cf267c7d79f70808286937ae74d6fcef4d4ef02db659d1d5569c2ecf70 (judge, candidate a69b94ad, base a62c6de6: valid, pass, parity ok); origin/evidence 6f855e8c recalibrate-0525-osf/run-20261213T235705Z.tar.gz sha256 1da21c8c4b5d440e62f9ce2cef08170d2edff225e70f09359952bd6a80c32283 (verified; pin.txt a69b94ad)
verdict: preflight valid-pass; recalibration pinned-4 ADOPT (recorded, not shipped pending C6 and §3.5 or owner disposition)

**§3.5 preflight, combined candidate `a69b94ad` against 0.5.24 (`py-0.5.24`, i9, 12 rounds): VALID PASS.**
- **Wikidata:** faster beyond noise at 8T 0.8776 [0.8684, 0.8870], 10T 0.9103 [0.8911, 0.9298] and 12T 0.9428 [0.9175, 0.9687]. Neutral at 1, 2, 4, 16 and 20T.
- **Text:** neutral at every count, 1 to 20T. No primary cell is slower.
- **Secondary:** random is faster at 1, 8 and 10T. Peak RSS is 0.947–0.964 on Wikidata at 10–20T, and at most 1.026 anywhere.
- **Harness note:** the OSF adoption panel's Wikidata 4T 0.8536 is not reproduced here (0.9849 [0.9615, 1.0088]). The two harnesses differ (inputs, placement, trims), and neither verdict changes.

**§5c recalibration at `a69b94ad`:**
- **Unpinned family:** no adoption at any count.
- **Pinned family:** one ADOPT. `mibz2-occ-3-12` (lazy 3/12) over the shipped `mibz2-oce-3-12` at 4 threads:
  - Wikidata x4 0.6707 [0.6604, 0.6812], Holm p 3.10e-15, peak memory 0.537.
  - Text 1.0117 [0.9930, 1.0308], inconclusive. Random 1.0034, inconclusive.
  - All other pinned cells: no adoption.
- **Prediction scored:** the registration predicted a text-blocked FINDING at pinned 4. It is an ADOPT instead, so the prediction failed. Text moved from SLOWER at `628eb52d` (1.0251) to inconclusive with OSF.

**Disposition under the frozen registration** (`2026-12-13-recalibration-0525-osf-registration.md`): the ADOPT is recorded (C2). Shipping it needs its C6 review and a §3.5 PASS on a retuned candidate. Until then the candidate keeps the shipped trims. The same retune failed §3.5 on 7 December (text 4T 1.0373 against v0.5.23). RELEASING §5c's "ships in the same release" conflicts with releasing without it, so the owner is asked which route 0.5.25 takes.
