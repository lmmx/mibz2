claim: none
by: claude-code
outcome: done
evidence: research/performance-model/forward-idea4.tsv (frozen at 7508b951); PR #3654 head 8b738c0ae1 (research/composition-probes/fanout1-unsplit-run-merge/README.md, data/census_wikidata.tsv, data/bench_wikidata_*.tsv; VM, prototype crate, baseline 4436c674)

**What was asked:** read the performance model's frozen idea-4 forward prediction against the moonshot swarm's build of idea 4 (fanout1-unsplit-run-merge, #3654), now that it has reported.
**What I found:**
- **The forward test did not run.** Both v1 and v2 assumed the idea's own census: 38.7% fewer retained rows, no new strips, 16-bit edges. The build did not reach that census.
  - The fanout-1 arms cut mean `m` by only 15–22%, to 88.8k–96.9k, while multiplying thick strips by 1.6–3.4×.
  - Only 1.3–2.6% of Open blocks reached `m ≤ 65,536`.
  - The one arm that reached u16 (`M2c`, 85% of blocks) is a different mechanism: welding without pullback, which adds 7.65× unique words.
- **It falsified the idea's premise, not the model.** The model's counted caution had said that even a uniform 38.7% cut leaves 90 of 233 blocks above 65,536. The build was worse than that.
- **The two counts agree.** Base `M0` mean `m` is 114,024 in the build's census, identical to the model's independent count.
- **No price can be scored.** The prototype's walk is not the shipped four-lane walk: its `M0` walk alone is 493 ms on the VM, against 336 ms for the whole shipped decode. Its walk saving per removed row (6–23 ns, VM) is therefore not comparable with v2's 1.84 ns (i9) or v1's latency-over-lanes price. No i9 run exists.
- **Where it lost is the term both versions lacked.** In the best arm `M1d`, construction (premerge plus elimination) rose by 199 ms and the walk fell by 91 ms. It ran 1.09× slower than `M0`, and slower still than shipped. That is construction growing with strips: the relation the proposal's §9 names as missing and §4's interval-cut example already showed.

**What's next:** nothing for idea 4, which is stopped. For the model, the forward test remains open for any change that does cut rows without adding strips. A strip-priced construction term is the first addition. It would have refused `M1` from the census alone: +1.6–3.4× strips against −15–22% rows.
