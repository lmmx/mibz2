claim: release-0-5-24
by: claude-code
outcome: partial
evidence: origin/evidence d0ca28c711aadcbbcaaa247d57dd48149777e35e (recalibrate-0524/run-20261202T210900Z.tar.gz, sha256 38f55b4e37c31f0c82cc69cf5085f8db0888af3fa43075498c04a2073bb1d833, recomputed locally and equal to the #145 post 7360141911); recipe 910642c3; decoder pin 4806dd53761e9683208bef209b1a1e68aacb5310
verdict: no-adoption

**What was asked:** read the §5c worker-count recalibration for the 0.5.24 candidate and record its verdict (RELEASING §3.4, §5c.4; stop_test 4).
**Identity:** bundle `commit.txt` 910642c3271cc9667fd711ec0c9a8d4ccf264c5b; `pin.txt` names `src`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` at 4806dd53; i9-10900K, rustc 1.99.1; started 21:09:00Z, finished 22:02:10Z. Wikidata x4 input digest 0b820d14… matches the established corpus.
**Validity:** 648 pinned and 1152 unpinned records, every one `termination = success`, `err` empty; one output digest per corpus across all 1800 decodes (byte parity across every arm). 12 paired rounds, as registered. The DRAM (IMC) diagnostic failed to count (`counters.py run --events imc` is not an accepted choice); it is unjudged, the recipe says "the verdicts stand", and it is recorded here as a recipe defect for the next §5c recipe, not a validity failure.
**Verdict (frozen rule, Holm alpha 0.025 per placement):**
- Pinned (14 cells): THE CHOICE none at 10, 8, 6 and 4 threads. Two cells reject Holm on Wikidata and fail the text guard, exactly the split the registration predicted: `occ-8-32` over `occ-7-28` at 10T, Wikidata 0.9273 [0.9169, 0.9379], text 1.0988 [1.0688, 1.1295] SLOWER; `occ-3-12` over `oce-3-12` at 4T, Wikidata 0.8604 [0.8467, 0.8744], text 1.0237 [1.0039, 1.0440] SLOWER. Both "A FINDING, NOT ADOPTED".
- Unpinned (25 cells): no cell rejects Holm (smallest p 0.653, `occ-9-36` at 16T); THE CHOICE none at 4, 6, 8, 10, 12, 16 and 20 threads.
**Result:** the shipped trims stay. Prediction (registration, frozen before data: "THE CHOICE: none", Wikidata/text split at pinned 10T and 4T) scored correct. No MONODROMY model prediction was computed (recorded as not run). No retune, so the candidate pin 4806dd53 is unchanged and the queued §3.5 preflight against v0.5.23 remains the valid next gate.
**What changed:** `bench-recalibrate-0524` removed from `bench/workstation-queue.txt` (bundle read); `bench-release-preflight` stays until its bundle is read.
**Next:** read the `bench-release-preflight` bundle (started 22:02:39Z, expected 22:23–22:28Z) and run `release_preflight.py verify` with the structured `preflight_*` receipt; `preflight_recalibration` = completed at 4806dd53 with this evidence.
**Incidents:** none
**Utility:** 3 | clears stop_test 4 of the P1 release on its exact pin.
