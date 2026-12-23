claim: release-0-5-35
by: release-chain
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](4a8254f120d00bb568957eacfe384db2ba81c5c6:release-preflight/20261222T102738Z.tar.gz)

# 0.5.35 physical release gate (release chain)

- `preflight_candidate`: `f90814c81981a79478f63ddde203ea283016a7bf`
- `preflight_base`: `49ca845b67fec72065650803fb8a789e8b0ddab6`
- `preflight_evidence_commit`: `4a8254f120d00bb568957eacfe384db2ba81c5c6`
- `preflight_bundle`: `release-preflight/20261222T102738Z.tar.gz`
- `preflight_sha256`: `3da71657c204c67d8eb207049a6a0d8b75dbdf869d6ef52c63cab60f4b623f99`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `f90814c81981a79478f63ddde203ea283016a7bf`
- `preflight_recalibration_evidence`: `84cbabdf2b770ff65f9b3236804b6abe4392e7af recalibrate-0535-retuned/run-20261222T041351Z.tar.gz (sha256 c191933d70aa1a579a0c9ee71365b99aa30972e1e478d4ec4f33766b5bca41fb), no adoption in any family; the shipped plan is retained`

Written by bench/release_chain.py from attempt receipts/bench-release-preflight/20261222T102732Z-908b157b4809. Deploy Release's own verifier
(`release_preflight.py verify`) re-judged the archive from the evidence branch and allowed
the release before this receipt was pushed; the agent's readback (the release delta) follows.
