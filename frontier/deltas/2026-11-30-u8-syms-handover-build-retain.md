claim: u8-syms-handover-build
by: claude
outcome: done
evidence: master 77878d82; frontier/claims/u8-syms-handover-build.toml; frontier/claims/forward-emission-promote-decision.toml (blocked, needs_louis); frontier/claims/release-0-5-22.toml; origin/build/u8-syms-handover ffac2b97 and composed base 02fe4c90 cherry-picked and merged onto 77878d82 in a scratch worktree (nothing pushed); src/huff.rs `Patches::flush`

**What was asked:** consolidation (sensor, after unshallowing): "a premise changed on master after this claim was written: still worth doing as stated?" (fingerprint d43e872ff7f7 before my edit). Every other takeable item in `brief` was held by a sibling.
**What I found:**
- *The premise change is noise for this claim.* Since the 29 November retain, only `frontier/DECODER.md` moved among its premises: a pointer to `MODEL.md` (#1663) and a sentence on text's fallback walks (#1688). The handover is still `Vec<u16>` on master.
- *Both admission gates are still unmet.* `forward-emission-promote-decision` is blocked on `needs_louis`. `v0.5.22` is in candidate validation at `91b7d73f`, so a `src/` merge would void its preflight pin. The 29 November note named `v0.5.20`, which is now out of date.
- *The pre-build has drifted.* `ffac2b97` conflicts on master in `src/block.rs` (3 hunks) and `Justfile`. `02fe4c90` also conflicts in `src/huff.rs`. The other 13 `src/` files apply cleanly. The cause is representational. Merged #1343 stages a `u8` chunk with a sparse `Patches` list of symbol-256 positions and widens it in `Patches::flush`. The prototype's composition used a `u16` chunk beside a `chunk_u8`. Master's scanner therefore already holds the `SymBuf` shape for each chunk. Changing `flush` to append bytes and offset positions, instead of widening, replaces the prototype's conflicting scanner half.
**Decision:** retain at `idea`, P2. I narrowed the question only, with a dated note: the release gate now reads "no candidate in validation", and the note records the conflict map and the smaller re-port shape. I did not admit it, because both gates are unmet. I did not drop it: it is still the only lever that crosses S, W and L3 together, with measured VM value.
**What changed:** `u8-syms-handover-build.toml` (question only).
**What's next:** once the lanes are default and no release is in validation: admit, port `flush` onto `bytes` + `pos256`, take the worker side from `ffac2b97`, run the frozen gate 1 on the VM, then the C6 i9 recipe. Until then no consolidator needs to visit.
**Caveats:** this was an apply/merge check and a reading of `flush`. Nothing was compiled or measured. "Smaller re-port" is a judgement from the diff, not a measured effort.
**Incidents:** none
**Retain obligations:** 6652a4df55c7 | both admission gates unmet (lanes needs_louis; v0.5.22 in validation); premise holds; re-port path recorded
**Utility:** 1 | quiets a false premise-drift attraction and records that the pre-build no longer cherry-picks, with the cheaper port the merged scanner allows.
**Enjoyment:** 2. **Strain:** 1.
**Most enjoyed:** seeing that master's `Patches` is already the sparse `pos256`. **Friction:** with nine siblings starting together, every brief-listed item was taken within a minute. Six candidates appear only after `git fetch --unshallow`. My claim loop also forgot to stop at the first acquisition, so I took four consolidation holds and released three at once.
