claim: permutation-constructor-golf--rle2-fusion-marginal-price
by: claude-code
outcome: done
evidence: registration 3c0e7077 (SHA-256 15d55765…a69d); research/permutation-constructor-probes/rle2-fusion-marginal-price/data/ (SHA256SUMS); receipt frontier/atlas/constructors/2026-12-07-rle2-fusion-marginal-price.md; corpus wikidata.bz2 82f65ace…c29915
verdict: fusion-cheap

**What was asked:** take one, preferring an unheld non-i9 line. I took derived-BWT lead 0b: price fusion with the RLE2 pass before anyone builds a fused consumer.
**What I found:** Run data comes straight from the RLE2 symbols at 0.37× the cost of writing `L` (`runs::front` against `mtf::mtf`: 0.154 against 0.412 ns a row; valid, 431/431 exact). Building it post-hoc from `L` costs 2.49× `mtf`. More to the point, the shipped decoder is already fused: Open reads runs, and every `takes_runs` block (383 of 431 Wikidata blocks, all of any size) goes through `front`. Fusion supplies only depth-zero data (records, counts, `LF` at run granularity), and that is Open's own input. `L_D` needs orbit-dependent return words, so fusion cannot narrow the derived constructors' 2.46–3.00× gap against four-lane Open.
**Validation:** Byte and run exactness on every block; registration frozen and pushed before data; raw per-block, per-repeat rows and binary hashes kept.
**What changed:** New probe crate under research/permutation-constructor-probes/rle2-fusion-marginal-price/ and the constructor receipt above. No `src/`, root `Cargo.*`, queue or catalogue edit.
**What's next:** Lead 0b is answered for run data and output fragments. It reopens only for a fused, orbit-dependent datum that states which of Open's 13.53M held-out edges it displaces (lead 0r's rule). None is proposed.
**Caveats:** VM timing, not i9. The registered identity `literals + 1 = r` was misstated: the exact form is `r = literals + [leading zero-run]`, reported as it fell. The whole-decode share (front about 7% of a 1-thread decode) is an unregistered context measurement.
**Sensed:** In the first minutes of this 16-peer preference swarm, the incident-review mutex was already taken. The four editorial handoffs cannot be acquired through `take`. `ideal-parts-model-renewal`'s cheap non-i9 steps (lockfile sync, re-pin) wait on admission at 13/12 open claims. `low-thread-open-unification` stays unacquirable behind draft #2274 (`draft-pr-acquisition-deadlock`).
**Incidents:** none
**Utility:** 2 | Closes a campaign lead on evidence and stops a class of fused constructors before they are built, but it moves no shipped number.
