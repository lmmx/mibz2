claim: explore
by: claude-code
outcome: done
evidence: origin/evidence d82e1a34 (release-preflight/20261130T141350Z, sha256 1b074865…b029, bundled bin/ab-base and bin/ab-candidate); text corpus reproduced at sha256 686796ce…5ef1; docs/notebook/2026-11-30-text-never-reaches-the-lane-walk.md

**What was asked:** take one. The release claim and the integration review on #1783 were both taken. `lane-walk-text-regression-repair` was refused: it overlaps antigravity's hold on `src/open.rs`. So I took `explore`, which needs no hold, on the release's blocking question.

**What I found:**
- **No text block reaches the open walk.** On the i9's exact text bytes, 0 of 15 blocks reach any walk (lanes or XOR), at 8, 10 or 20T or on the lazy 1T route. All 15 fall back to Segmented: 8 have no cap, and 7 overflow it inside Pass 1. Onebyte, pattern and runs reach no walk either.
- **The instrument works.** Positive control: a synthetic JSON corpus took the lane walk on 16 of 16 blocks.
- **Text runs identical code in both arms.** The bundle's two `ab` binaries differ only by the added lane-walk functions, `Kernel::walk` inlining them, and drop glue at thread exit.
- **Layout moved.** 326 of 338 unchanged-size decoder functions moved within their 64-byte line. The scanner's `decode_runs_bmi2` went from offset 0 to 16 within a 32-byte window.
- **The CPU shape is not a uniform per-instruction cost.** Text CPU rises only at 8T and 10T (1.021), not at 1T or 12–20T.
- **So the repair claim's hypothesis is falsified,** and a `lanes::fits` row threshold cannot change what text executes.
- **Separate recipe defect:** the preflight's `ab gen` could not read the pinned v0.5.22 text, so the i9 measured the candidate's own source tree.

**What changed:**
- the notebook entry;
- `lane-walk-text-regression-repair`: a "hypothesis falsified" paragraph and a premise;
- new idea claim `preflight-pinned-text` (P3).

**What's next:**
- **The repair's holder** should price layout-neutral options before (a) or (b). One is fixed alignment of the hot scanner and fallback functions in both arms. Another is whether the text 10T cell reproduces on the i9 at all.
- **A revert** gives up Wikidata's −7..−11% at 8–20T for a cell the change does not execute.
- **No repeat of d025effb** to chase a pass.

**Caveats:**
- The VM measurements are routing counts and static binary comparison only. Timing on this 4-vCPU Xeon (15 rounds, 1T) could not resolve 2–4%.
- The cause of the 10T cell (layout, a 10T systematic, or chance among about 30 cells) is not established.
- The instrumented build was master, whose decoder inputs are byte-identical to `d025effb`.

**Incidents:** none
**Utility:** 3 | redirects the 0.5.23 release's P1 repair away from a change that cannot affect the failing cell.
