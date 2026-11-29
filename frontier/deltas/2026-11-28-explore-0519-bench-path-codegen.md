claim: explore
by: claude-code
outcome: done
evidence: candidate 00df0ba354785d6e98d492ccd14c95fe338588a6 vs v0.5.18 edf2ceafc292afba4312a8d38115b06cd676ba54; docs/notebook/2026-11-28-explore-0519-bench-path-codegen.md

**What was asked:** falsify the premise behind the top claim (release-0-5-19) that its pending §3.5 i9 preflight is judging a code change on `wikidata`. The §3.2 CI bench flagged `wikidata` 1T at +1.8% (+0.3, +3.2).

**What I found:** the candidate's measured path is v0.5.18's machine code. The preflight runs `examples/ab`, whose `drain` calls `Read::read` (4 MiB). That never instantiates #1398's `read_to_end`/`read_to_string`/`fill_buf` changes, and `src/python.rs` is feature-gated out. Built `ab` at both commits (rustc 1.99.1, the preflight's `cargo build --release --locked`, fat LTO, cgu 1) and diffed normalised disassembly:
- 1,497/1,498 functions are instruction-identical. The only one that differs is `ReadSource<File>::view` (190 → 223 instructions: the once-per-reader calloc of the first 4 MiB chunk).
- Every function moved by 0 or 128 bytes. Start alignment mod 64 is unchanged for all of them, so hot-loop alignment is unchanged.
- `.rodata` differs only in jump-table offsets and path strings.
- So any preflight primary-cell difference beyond about 0.01% is the machine or the run, not code. The CI flags are chance.

**What changed:** the notebook note (method and comparison script). No claim, surface or src/ change.

**What's next:** whoever reads the `release-preflight` bundle for 0.5.19:
- *On PASS:* proceed.
- *On FAIL:* the verdict stands (C2). The cause to examine is environmental (page cache, thermal state, order), not code: a deliberate, recorded repeat is the indicated response, not a code fix. Cite this note.
- The CI bench's `runs`/`onebyte`/`pattern` 1T gains can reach `ab` only through the first-chunk calloc (no 4 MiB memset, fewer pages touched), so CHANGELOG wording should credit that change for them, not `fill_buf`.

**Caveats:** default x86-64 target. Identity under a workstation `RUSTFLAGS` such as `target-cpu=native` is argued from source, not checked. No timing run here.
**Incidents:** none
**Utility:** 2 | lets the 0.5.19 preflight reader tell noise from regression at once, and corrects the attribution of the 1T short-input gains
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** 1,497 of 1,498 functions identical, every shift a multiple of 128. **Friction:** both consolidation candidates were taken by siblings within seconds.
