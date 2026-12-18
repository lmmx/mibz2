claim: release-0-5-27
by: claude-code
outcome: done
evidence: v0.5.27 = py-0.5.27 = ea0bbacc1cbfcb5c03529b6dd688798c67143fc4 (Deploy Release run 49410660845 from master 7ae1ec626d6ef2f742de0592afbaee3e1aa2d325; CI publish run 49411195686 success); crates.io max_version 0.5.27; PyPI 0.5.27 with 5 wheels + sdist; docs.rs 0.5.27 doc_status true; Release body replaced from CHANGELOG by Release Notes (#3382, c3b6184a)

**What shipped:** 0.5.27, compared with 0.5.26:
- **`BzReader::parallel_in_memory`** (#3364). It is a public reader for input held in memory, and it crosses 6 GB/s: Wikidata ×4 (838,800,784 bytes) at **6.30 GB/s**, against 5.45 for `BzReader::parallel`, at 10 threads on the i9-10900K, lent through `fill_buf` (6.23 GB/s through `Read`).
- **decode_parallel's parallel placement** (#3366). Wikidata's API return is 8.5–14% faster at 10–20 threads, and +1.9 ms at 4T, a cost the owner accepted (#3374).

**How it was gated:**
- **§3.5:** `bench-release-preflight` 0e5fb4d9 against py-0.5.26 read **VALID FAIL** on Wikidata 16T, 1.0131 [1.0011, 1.0252] (bundle sha256 912cd77c). Louis authorised the exact-pin owner waiver (#3380). The frozen verdict is unchanged, with no repeat and no revert. `release_preflight.py verify` at master 7ae1ec62 read PASS (owner-exception), and the Deploy workflow's own verify passed.
- **decode_parallel:** #3366's §2c screen is reused.
- **§3.2:** paired Benchmark run 49400260845 succeeded.
- **§3.1:** master Test succeeded at 052a8b5a, 97bcf9f6, cbc34f3a and 61e20078, all with source identical to the pin. b634329b's pre-commit failure was the runner's clippy-install conflict, and the later runs passed. Fingerprint succeeded at 0e5fb4d9. §5c: not required.
- **Build inputs:** `git diff 0e5fb4d9 7ae1ec62` over `src`, `Cargo.*`, `build.rs`, `pyproject.toml`, `python`, the toolchain and `.just` is empty; only the version lines differ at the tag.

**Notes and History:**
- The CHANGELOG [0.5.27] section is curated around the milestone, with the API, corpus size, contract and machine, and the 16T figure is disclosed (#3382).
- The GitHub Release body was replaced from it.
- History has the written milestone section (#3377).

**Queued (#3383; ready tags at ea0bbacc):** §5 `bench-release-scaling` (v0.5.27 against py-0.5.26), `bench-release-decode-parallel` (v0.5.27 against v0.5.26) and §5a `bench-crossover`.

**Follow-ups, independently takeable, in order:**
1. **Read back the three queued runs.**
   - Verify each SHA-256.
   - Copy each `recorded/` directory into `bench/release-scaling/` and `bench/release-decode-parallel/`.
   - Check the live History views in a fresh and a returning profile (RELEASING §5).
   - Record the §5a crossover verdict.
2. **The owner's in-memory History mode** (journal #3378): add the in-memory reader as its own interactive History view.
   - **Harness arms.** Add `ab` arms for `BzReader::parallel_in_memory` read through `Read` and lent through `fill_buf`, beside matched `BzReader::parallel` arms in the same build.
   - **Recipe.** Add a `bench-release-in-memory` recipe with a corpus-size choice (×1 and ×4 Wikidata) over the release thread grid.
   - **History.** Add a separate History asset section and view, distinct from the streaming and whole-output histories, with the 6.30 GB/s milestone point marked.
   - **Release benchmarking.** Add a RELEASING §5 line so it is recorded at every release.
   - **Verification.** Verify it live.
3. **The downstream bump** (§6.2): mibz2 0.5.27 in lmmx/wikidata-pq's `reshape/Cargo.toml`.
4. **The §6a release-reader review** and its blog disposition.

**Utility:** 3 | The campaign's principal objective, 6 GB/s on Wikidata through a public production API, reached users in a published release the evening it was validated.
**Incidents:** none
