claim: release-0-5-37
by: release-chain
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](b6d46e3b00e35242d9f77cbd070bb68fb1787d5e:release-preflight/20261225T052320Z.tar.gz)

# 0.5.37 physical release gate (release chain)

- `preflight_candidate`: `24c75b11588908ac39a310ca4069f28cc2302273`
- `preflight_base`: `8915673701f3867c67e6155d46f53c3b4095dbf7`
- `preflight_evidence_commit`: `b6d46e3b00e35242d9f77cbd070bb68fb1787d5e`
- `preflight_bundle`: `release-preflight/20261225T052320Z.tar.gz`
- `preflight_sha256`: `627a55447225680cc9dc11cae858bca5f282f0bf6feb32f4fcba86b09631e7da`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `24c75b11588908ac39a310ca4069f28cc2302273`
- `preflight_recalibration_evidence`: `3fee1aac8e051e569ca010d0a44b0b24bc56d9cf recalibrate-0537-r3/run-20261225T040123Z.tar.gz (sha256 a2aa6d11ae5e24bbcef8768c48d94c082a18875e47d24218dd7d498eb5306e8e), no adoption in any family; the shipped plan is retained`

Written by bench/release_chain.py from attempt receipts/bench-release-preflight/20261225T052316Z-d84749b92237. Deploy Release's own verifier
(`release_preflight.py verify`) re-judged the archive from the evidence branch and allowed
the release before this receipt was pushed; the agent's readback (the release delta) follows.
