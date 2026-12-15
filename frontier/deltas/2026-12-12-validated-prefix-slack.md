claim: decoder-composition--validated-prefix-slack
by: codex
outcome: done
evidence: research/composition-probes/validated-prefix-slack/results.json, origin/evidence:pool-delivery-delay/run-20261208T131145Z.tar.gz at 64533b0a46cf5d9b7198a2487be9cf0ebeaaeb79

Retrospective sensitivity only, frozen 45f173b42. Original delay verdict UNTESTED, no new run. All 12 anchor timelines reproduced under zero changes. Applying a hypothetical 1/8 post-Huffman span reduction, final take moved by median 0.076 ms for reader propagation alone and 9.411 ms with the same workers reused and window enforced. Prioritise worker reuse under this model. The second criterion missed, only 12.93% median of locally 50 µs early jobs are individually short in the dependency graph. 216 deadline checks passed. Do not transfer these times to BzReader or the tour.

Utility: 2 | Provides a falsifiable alternative to pricing a private prefix by its own caller's deadline alone.
