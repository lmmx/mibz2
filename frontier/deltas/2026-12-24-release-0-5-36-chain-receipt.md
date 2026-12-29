claim: release-0-5-36
by: release-chain
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](0aaab0d8bc0f919a491f6c90bff2a0fd4da22241:release-preflight/20261224T104449Z.tar.gz)

# 0.5.36 physical release gate (release chain)

- `preflight_candidate`: `8cc3954e253cae5d514de5836eddbbcaa769ce29`
- `preflight_base`: `de62367f42d7912b58bc93cbffe32e556aa2a11a`
- `preflight_evidence_commit`: `0aaab0d8bc0f919a491f6c90bff2a0fd4da22241`
- `preflight_bundle`: `release-preflight/20261224T104449Z.tar.gz`
- `preflight_sha256`: `63100cb428d35b8421a058196afccf97f927d80e370fb54e1549a96b651295dd`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `8cc3954e253cae5d514de5836eddbbcaa769ce29`
- `preflight_recalibration_evidence`: `89cdb355785e0be60f4d5096eb949eb2c426eb32 recalibrate-0535-retuned/run-20261224T080332Z.tar.gz (sha256 6d3768a72b603b91dc0f73dd3dca61dc3e929d3b9f7b7f097e33eb6bfd42b08d), no adoption in any family; the shipped plan is retained`

Written by bench/release_chain.py from attempt receipts/bench-release-preflight/20261224T104444Z-0b845988af98. Deploy Release's own verifier
(`release_preflight.py verify`) re-judged the archive from the evidence branch and allowed
the release before this receipt was pushed; the agent's readback (the release delta) follows.
