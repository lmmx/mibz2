claim: grothendieckian-synthesis--fused-interval-cut
by: claude-code
outcome: done
evidence: research/synthesis/fused-interval-cut/ (README.md with the registration frozen at b7e98d1fa7 before any code; harness/{src/main.rs,screen.sh,score.py}; checker/{lemmas.py,report.txt}; data/{counts.jsonl,screen-dev.jsonl,screen-dev-score.txt,env.txt}); research-only hook `construction::set_keep_interval` (src/ideal/construction.rs, src/open.rs `construct_in`/`take_in`, compiled only with `ideal-construction`)

**What was asked:** `take one`, preferring the owner's direction C: obtain the interval cut's consequence (72% fewer dependent walk steps) without constructing the intermediate object, by fusing evaluation with construction or another representation, not by reviving the #2664 builder.
**What I found:**
- **The derived column is not needed (proved; checked).** First return is transitive, so the residual table #2616 walked is the first-return table of LF itself on a kept set S' of L's rows (T1). The thin pieces of L's runs inside the cut form K, and K ⊆ S' (T2). Exhaustive checks: 299,312 and 673,050 cases, 0 failures. On the corpus, 0 rows of K lie outside S' on all 233 blocks.
- **Fused construction, exact.** Open's own elimination with its classification changed (pieces outside the cut eliminated, thin pieces inside kept) builds T_K in one streaming construction. There is no derived column, return word, token dictionary or second construction. It is byte-exact on all 233 Open blocks with the four-lane walk, and takes 27.4k dependent steps per block against Open's 114.0k (76% fewer).
- **Frozen screen: STOP.** K was slower in 9 of 9 AB/BA pairs, at ρ = 2.907. The construction costs 6,163 µs more per block and the walk saves 176 µs. The fused form costs 8.0 ms per block, the same as the stopped builder's 8.4 ms. The price was the induction itself (49k strips per block against Open's 3.2k), not the intermediate object.
- **The exchange rate.** In place, the walk is worth about 2.0 ns per dependent step removed (3.8 ns per extra eliminated strip). Any direction-C representation must acquire a removed step for less than one L2 access. That excludes anything that touches memory once per removed step.
**What changed:** research/synthesis/fused-interval-cut/, a research-only kept-interval hook under `ideal-construction` (no default or production path changed), this delta and one dead-ends row.
**What's next:** None owed on this cut. The hook prices Open's own construction on any interval-restricted kept set with no new builder. The 2 ns-per-step rate is a paper test for later direction-C proposals. The consequence's remaining value is span, which anchor cuts of Open's own walk already supply where span binds (in-block-cut-glue-threaded-open).
**Caveats:** Development host only (4 vCPUs, 8 threads oversubscribed, as #2616 and #2664), with worker times that include preemption. Scoped to `fixed:GF:1:4`, LIMIT 16, and the shipped elimination. After the screen, the harness was rustfmt-ed and given one clippy allow, with no logic change; a fused rep was re-run on the formatted harness and matched the hash.
**Sensed:** CODE RED obstructions (#2253, #2831, #2833, #2835, #2837) were held, external or blocked; none was independently takeable. No other live hold in this programme.
**Incidents:** none
**Utility:** 3 | It answers direction C's first question exactly and closes it. It also gives the programme a measured exchange rate for dependent steps, which prices future representation ideas before anyone builds them.
**Enjoyment:** 4. **Strain:** 1.
