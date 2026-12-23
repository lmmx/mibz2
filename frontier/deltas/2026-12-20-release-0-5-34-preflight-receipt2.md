claim: release-0-5-34
by: claude-code
outcome: partial
verdict: preflight-pass
evidence: origin/evidence 6d4b0734ef5a70d9277d64df14d8332405f42260; release-preflight/20261220T215125Z.tar.gz (sha256 2a1b7673170cc011b32a7e004638b019eab08987a7c4fcb43048063abb08e7ce); [per-API comparison](2026-12-20-release-0-5-34-apis-readback.md); [worker-count sweep](2026-12-20-release-0-5-34-sweep-readback.md)

# 0.5.34 physical release gate (receipt corrected)

This receipt supersedes 2026-12-20-release-0-5-34-preflight-receipt.md in one field. That receipt gave as `preflight_recalibration_commit` the master commit the sweep ran from (`36ead93e`). The correct value is the commit whose worker-cost inputs the sweep measured: the pin `7adb4a0d`. `bench-recalibrate-0534` built its decoder in a worktree at the pin, checking `src`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` against the pin's digest `4c5bea20…`, and the release ships that pin. The worker-cost paths changed between the pin and `36ead93e` (later research recipes under `.just/`, `Justfile`, and research Cargo features) are not in what is shipped or measured. Everything else is unchanged from the first receipt.

- `preflight_candidate`: `7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b`
- `preflight_base`: `3271d52f660922c0d5d08856b407fa67e069f665`
- `preflight_evidence_commit`: `6d4b0734ef5a70d9277d64df14d8332405f42260`
- `preflight_bundle`: `release-preflight/20261220T215125Z.tar.gz`
- `preflight_sha256`: `2a1b7673170cc011b32a7e004638b019eab08987a7c4fcb43048063abb08e7ce`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b`
- `preflight_recalibration_evidence`: `6ec656534d7e7f0447c4259ab445efd18dd2666d recalibrate-0534/run-20261220T193402Z.tar.gz (sha256 b92f65ceda2d8374d9aac810d3019c828d122abc97aba6b2c25921c3a3ce59a4), no adoption in 15 choices; the shipped plan is retained`

The i9-10900K ran the pinned candidate against v0.5.33. The attempt was 20261220T215120Z-36ead93edb57 at ready pin 36ead93e, from 21:51:20Z to 22:19:19Z, exit 0. The archive's SHA-256, recomputed from the file read back from origin/evidence, equals its sidecar and the evidence receipt. Replaying the frozen judge (`release_preflight.py judge --candidate 7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b --base 3271d52f660922c0d5d08856b407fa67e069f665`) returned PASS, matching the bundle's `outcome.txt` (VALID PASS).

**Wikidata (regular corpus) wall, candidate over base with 95% interval:** 1T 0.9895 [0.9829, 0.9962], 2T 1.0190 [0.9993, 1.0392], 4T 0.9830 [0.9623, 1.0042], 8T 0.9743 [0.9676, 0.9811], 10T 0.9590 [0.9014, 1.0203], 12T 0.9948 [0.9527, 1.0388], 16T 0.9680 [0.9425, 0.9941], 20T 0.9590 [0.9163, 1.0038]. No interval lies wholly above one. 1T, 8T and 16T are confirmed faster.

**Text and the breadth corpora.** Text has no interval wholly above one; 4T, 10T, 16T and 20T are faster. Every breadth corpus at 8T and 10T is at or below one, and their 1T intervals include one. RSS ratios stay within 1.0110.

**Scope.** This gate times the streaming reader on the regular corpus. The per-API comparison (2026-12-20-release-0-5-34-apis-readback.md) covers every API on x1 and x4, with its two owner-accepted trade-offs.

**Gates.** All gates for publication now hold: §3.1 CI green by equivalence; §3.2 paired CI bench run 50631001244, no change; §3.3 features reviewed; §5c sweep, no adoption; §3.5 preflight, VALID PASS; the per-API comparison FAIL, with both trade-offs accepted by the owner; and owner approval conditional on this preflight, with `bump=patch` (docs/journal/decisions.md, 20 December 2026).

Next: Deploy Release `candidate=7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b`, `bump=patch`.
