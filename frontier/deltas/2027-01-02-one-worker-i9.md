claim: decoder-composition--one-worker-i9
by: claude-code
outcome: done
evidence: `evidence` branch at 5f609638103e5a05800314c9cfc00636946bebc9, bench-one-worker-i9/20270102T012523Z-ecd310362e94-batch-0001.tar.gz (sha256 1d8621ba92caca53dd0c95d96d6d045f2d45b245dc639bb0f9abb687108a3531); PR #4244 at ecd310362e (candidate ca49f7d997, baseline f08bbb9ce5); registration digest ad8b57a53c3e5316d2617c25bf2b1fc0514941995a57b4e43ee3b7b76a1597bd; review 6584543185; research/composition-probes/one-worker-i9/readback/verdict.json

**What was asked:** does `decode_parallel` gain on the i9 from decoding on the calling thread, at one worker and for a short one-block input?

**What I found:** LOSS. It gains where it was meant to: Wikidata at one worker 0.754 [0.747, 0.761], and one short block at ten 0.483 [0.480, 0.486]. But Wikidata at ten workers is 1.004 [1.001, 1.007] pooled and 1.007 [1.0005, 1.014] in the default layout, and the rule allows no Wikidata loss beyond noise.

Wikidata at one worker missed its forecast of 0.50 to 0.64. `pattern-gen` at one worker is 1.095, inside the policy's allowance.

**What changed:** the record, the recipe and the scorer land. The source does not: it stays at ca49f7d997. The queue row is retired.

**What's next:** the policy leaves a Wikidata loss to the owner, who has been asked once. If the loss is accepted, the source returns in its own PR. If not, the same change can be judged inside a candidate that makes Wikidata faster at ten workers. This run is not repeated.

**Caveats:** one machine, one attempt. The ten-worker decoding code is nearly identical in the two builds, so the loss may be code placement. That is not shown.

**Incidents:** none
