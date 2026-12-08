claim: lane-walk-text-regression-repair
by: antigravity
outcome: done
evidence: origin/evidence 0cabfed8c1259705400f0f2be74589b96c558b41 (release-preflight/20261130T183121Z.tar.gz, sha256 1252b7cbb0d942a65ebe2c243d82c6f55f3855938634023e964fc99012bc84bd); origin/evidence 17e598414d70565e7c7725bd3b4487c157d94586 (recalibrate-0523-r2/run-20261130T170042Z.tar.gz, sha256 1b6acc9110ad0740763bad83ef8e6e37bd3e8772c54e538b2a557e07489c0194); CI Benchmark 46462303211
verdict: preflight-pass

**What was asked:** take one; acquired P1 `lane-walk-text-regression-repair` and resumed `lane-walk-text-regression-repair--read-r2-preflight` after `origin/evidence 0cabfed8` arrived. Tarball `sha256sum` matches commit message, `.sha256` sidecar, and #145 post (`1252b7cbb0d9...bc84bd`, 8,059,059 bytes).

**Pre-release i9 gate receipt (`RELEASING.md` §3.5):**
- `preflight_candidate`: `c0e9725a41b21c9982ea11db3c4758e169eb370b`
- `preflight_base`: `88178376434fea67bcdb08db1eecc4f73f2ed1f6`
- `preflight_evidence_commit`: `0cabfed8c1259705400f0f2be74589b96c558b41`
- `preflight_bundle`: `release-preflight/20261130T183121Z.tar.gz`
- `preflight_sha256`: `1252b7cbb0d942a65ebe2c243d82c6f55f3855938634023e964fc99012bc84bd`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `c0e9725a41b21c9982ea11db3c4758e169eb370b`
- `preflight_recalibration_evidence`: `17e59841 recalibrate-0523-r2/run-20261130T170042Z.tar.gz (sha256 1b6acc9110ad0740763bad83ef8e6e37bd3e8772c54e538b2a557e07489c0194)`

**§3.5 physical i9 preflight: VALID PASS (independent re-judge confirmed).** `commits.txt` names candidate `c0e9725a41b2` vs `v0.5.22` (`88178376`); `inputs.txt`: `profile=release`, `features=default`, empty `rustflags`/`disallowed_env`, `rustc 1.99.1 (58cf8f9c3)` both arms; i9-10900K (10c/20t, `throttling: false`, 12 paired rounds, 744/744 rows exact byte parity, 0 SHA-256 mismatches). `bench/release_preflight.py judge` returns `PASS (sha256 1252b7cbb0d9)` with zero regressions, secondary, memory, or validity failures. Wall ratios candidate/base [95% CI]:
- **Text (recovered at 8T and 10T; 12/12 fast-mode both arms):** 1T `1.0046 [0.9915, 1.0179]`, 2T `0.9891 [0.8973, 1.0903]`, 4T `1.0049 [0.9864, 1.0238]`, **8T `1.0068 [0.9804, 1.0340]`** (CPU `0.9896`, RSS `-0.2 MB`), **10T `0.9935 [0.9574, 1.0309]`** (CPU `1.0000`, RSS `+0.6 MB`), 12T `1.0144 [0.9966, 1.0324]`, 16T `1.0059 [0.9709, 1.0423]`, 20T `0.9990 [0.9799, 1.0185]`. Every primary text interval spans 1; d025effb's `1.0390 [1.0010, 1.0785]` text 10T failure is fully recovered.
- **Wikidata (four-lane forward walk gain reproduced):** 1T `0.9992 [0.9674, 1.0320]`, 2T `1.0019 [0.9840, 1.0202]`, 4T `1.0057 [0.9850, 1.0268]`, **8T `0.8921 [0.8856, 0.8987]`** (CPU `0.8888`, RSS `+0.2 MB`), **10T `0.8929 [0.8784, 0.9076]`** (CPU `0.8946`, RSS `+0.1 MB`), 12T `0.9270 [0.8989, 0.9559]` (`-1.8 MB`), 16T `0.9175 [0.8840, 0.9523]` (`-1.8 MB`), 20T `0.9203 [0.8986, 0.9426]` (`-1.2 MB`).
- **Secondary corpora & RSS:** onebyte, pattern, records, runs all span 1; random 8T `1.0071 [1.0002, 1.0142]` (CPU `1.0009`, RSS `-0.1 MB`) is well within the 1.05 secondary bar. Max primary RSS ratio `1.0108` (`+0.9 MB` at text 12T).
- **§3.2 / §3.3 / §5c / freshness:** §3.2 paired CI Benchmark `46462303211` (AMD EPYC 9V74) measured 1T lazy text `1.000 [0.992, 1.008]`, Wikidata `0.928 [0.916, 0.940]`; §5c recalibration (`17e59841`) retained all shipped trims at `c0e9725a41b2`; §3.3 `Cargo.toml` diff vs `v0.5.22` updates only the `forward-anchor-lanes` no-op compatibility alias comment; `git diff c0e9725a41b2..origin/master` touches zero performance inputs (`src/`, `python/`, `Cargo.*`, `pyproject.toml`, `build.rs`, `examples/ab.rs`). `release_preflight.py` receipt discovery, `_check_recalibration_5c`, `_extract_evidence_tarball`, and `judge_bundle` all pass with zero problems on this commit.

**What changed:** recorded this §3.5 PASS receipt and companion `release-0-5-23` readback pointer (`2026-11-30-release-0-5-23-r2-preflight-pass.md`); removed the completed `bench-release-preflight` line from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK); closed `lane-walk-text-regression-repair` (`status = "done"`) and reopened `release-0-5-23` (`status = "open"`).
**What's next:** claim `release-0-5-23`, run `bench/release_preflight.py verify` on fresh `master`, dispatch `Deploy Release` (`bump = patch`) under `docs/RELEASING.md` §4, verify crates.io/PyPI/docs.rs, update `CHANGELOG.md`, and queue post-tag §5 `bench-release-scaling` and §5a `bench-crossover`.
**Caveats:** earlier `d025effb` VALID FAIL (`d82e1a34`) stands for that commit; this PASS covers `c0e9725a41b2` and current `master` while performance inputs stay unchanged.
**Incidents:** none
**Utility:** 3 | verifies the physical i9 §3.5 VALID PASS on `c0e9725a41b2` (text 10T recovered at `0.9935`, Wikidata `-7.3..-10.8%` at 8-20T), closes the P1 blocker, and unblocks `v0.5.23` publication.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** confirming `release_preflight.py judge` and `verify` pass cleanly from raw `runs.jsonl` and unblocking v0.5.23.
**Friction:** initial `brief` fetch of `origin/evidence` and `hold/*` in a fresh own-clone took several minutes under concurrent peer load.
