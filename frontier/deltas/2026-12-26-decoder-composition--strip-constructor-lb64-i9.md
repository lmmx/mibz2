claim: decoder-composition--strip-constructor-lb64-i9
by: claude-code
outcome: partial
evidence: research/composition-probes/strip-constructor-lb64-i9/{README.md,patches/,results/,i9/}, bench/cooperative/bench-strip-constructor-lb64-i9.json, base 29ce1ebc82

**What was asked:** port b2v9 (#4106) and H81 (#4105) to one current master, compare them there, test LB64 on top, and register one i9 comparison in place of both PRs.
**What I found:** in weighted counts on Wikidata, H81 costs 3.5–3.6% less than stock and b2v9 3.8–3.9% less. b2v9 leads H81 by 0.27%, but only because of fewer branch mispredictions: on instructions alone H81 leads by 0.6%. LB64 on b2v9 takes a further 1.4–1.7% on Wikidata and costs 0.1–0.15% on the distinct blocks of h06, where it cost 0.5–0.6% before it learned to stop trying. #4106 had dropped the bounds check on link ids that the unsafe elimination relies on; it is restored and tested. No physical result.
**What changed:** the registration, with both constructors as arms, since the counts do not choose between them. Forecast for ×4: 0.977 for b2v9 and 0.968 with LB64, against stock.
**What's next:** independent review at the exact head, then the owner's go-ahead to queue. The constructor's production PR waits for the run. LB64 needs its own production PR, restated for Rust 1.80, with an unsafe review.
**Caveats:** counts of one worker, no contention; the 60% carried from counts to time is a guess. The 0.2% between the constructors will not be resolved by 128 rounds.
**Incidents:** none
