claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: Test 49176532387 and Miri 49176536941 and Fingerprint 49176539140 (a69b94ad, green); Test 49176534621 (bench/recalibrate-0525-osf 4aa3fb9f, green); Benchmark 49176541451 (a69b94ad against a62c6de6); ready/bench-release-preflight a69b94ad; ready/bench-recalibrate-0525-osf 4aa3fb9f; receipts/bench-release-preflight/20261213T232908Z-a69b94ad602b/started.json

**§3.1 at the combined candidate `a69b94ad`:** Test, Miri and Fingerprint passed on `release/0-5-25-candidate-osf`, and Test passed on the recipe branch at `4aa3fb9f`.

**§3.2 paired bench against 0.5.24** (run 49176541451; AMD EPYC 9V45, 4 cores, 10 rounds; base `a62c6de6` = `py-0.5.24`):
- **Wall:** no cell is slower beyond noise on any corpus at 1, 2 or 4 threads.
  - Wikidata is +0.7%, +1.0% and −2.3% (−4.8%, +0.3%).
  - Text is +0.9%, +4.4% (−2.4%, +11.6%) and −4.2%. Every primary interval spans zero.
- **Faster beyond noise:** random 1T/2T (−3.4%, −3.5%) and records 1T/4T (−1.4%, −3.4%).
- **Peak RSS:** within −2.5% to +3.2%.

OSF acts mostly at higher thread counts, which the i9 measures. No secondary trade-off arose.

**Ready tags ahead of green, by owner instruction.** At 23:17Z the owner said: "expedite the i9 runner preflight, we can still get ci checks without holding up". So `ready/bench-release-preflight` (`a69b94ad`, args `a69b94ad…,py-0.5.24`) and `ready/bench-recalibrate-0525-osf` (`4aa3fb9f`) were set while Test and Miri were still running, a one-off departure from "frozen, reviewed and green". Every CI check finished green by 23:40Z, so nothing ran on a red input. The evidence branch had no earlier receipt at either pin.

**Running:** the preflight started on the i9 at 23:29:08Z (ETA 00:29Z). The recalibration is queued behind it. Both are read back against `py-0.5.24` and the frozen `2026-12-13-recalibration-0525-osf-registration.md`.
