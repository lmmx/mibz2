# The 0.5.23 text regression does not run the lane walk

Summary: on the i9 preflight's exact text corpus, 0 of 15 blocks reach the four-lane walk at
any thread count. Text's executed instructions are identical in base and candidate. The
`lane-walk-text-regression-repair` hypothesis (`lanes::fits` takes text blocks with fewer than
65 536 rows) is falsified, and a row threshold cannot change text.

## What was measured (VM, 30 November 2026; claim `explore`)

**Corpus, reproduced byte for byte.**
- The bundle `release-preflight/20261130T141350Z` (origin/evidence d82e1a34, sha256 `1b074865…b029`) records `corpus_text_sha256=686796ce…5ef1`.
- Its `console.log` shows that `ab gen` could not read the pinned v0.5.22 tree: "pinned v0.5.22 unavailable: git ls-tree … 88178376… src/ failed". It fell back to the build directory's own tree (`text source: working tree`, 15 927 870 bytes, `67ab5a0d…`).
- I rebuilt `ab` in a history-less copy of `d025effb`'s tree and ran `ab gen DIR 4`. The result is `text.bz2` sha256 `686796ce…`, identical to the i9's.

**Routing.** I instrumented master (`d025effb`'s decoder; only harness and frontier files differ) with a throwaway per-block log in `OpenCellsOf::invert_runs` and `Kernel::walk`. These are the default `mibz2` arm's numbers, plus the forced lazy route at 1T:

| corpus (i9 bytes) | threads | blocks via `invert_runs` | `cap` admits | open walks (lanes or XOR) |
|---|--:|--:|--:|--:|
| text | 8, 10, 20 | 15 | 7 | **0** |
| text, `mibz2-workers-lazy` | 1 | 15 | 7 | **0** |
| pattern / onebyte / runs (`ab gen 4`) | 10 | 21 / 1 / 1 | – | **0** |

- The 8 text blocks with `cap=None` go straight to the fallback. The 7 that are admitted overflow the cap inside Pass 1 (`try_run` returns `None`), so they fall back to Segmented as well.
- Positive control: a synthetic JSON corpus took the lane walk on 16 of 16 blocks (`m ≈ 180 000`, `fits=true`). The instrument works.

**The binaries the i9 ran** (`bin/ab-base`, `bin/ab-candidate` from the bundle, compared with `nm -S` and `objdump`):
- **Added:** only the lane-walk functions (`lanes::Walk::{start, run::<1..4>, spill_word, flush_full_chunk}`, `open::emit`).
- **`Kernel::walk`:** grew from 3 717 to 10 977 bytes, because lanes and emit were inlined into it.
- **The two `OpenCellsOf` worker-launch closures:** grew by 254 and 441 bytes. Their call sets are unchanged; the extra is the drop glue for `lanes::Arena`, run at thread exit.
- **Layout:** of the 338 unchanged-size decoder functions, 326 moved to a different offset within a 64-byte line.
  - The scanner's `block::decode_runs_bmi2` moved from offset 0 to 16 within a 32-byte window, and `block::decode_runs` from 16 to 0.
  - `block::read_item_with_scratch` moved from 0 to 16.
  - DECODER.md: the i9-10900K carries the JCC-erratum mitigation, and alignment swings tight loops by about 1.5–3.1% of 1W wall.

## What it means

- **Text runs the same instructions in both arms.** The text 10T cell (1.039 [1.001, 1.079]) is caused by something other than the walk's work. Candidates:
  - a layout or alignment effect on code text does run (scanner or Segmented fallback);
  - a 10T-specific systematic effect: onebyte 10T 1.018 and pattern 10T 1.024 are also wholly above 1, and neither runs the walk;
  - a chance exceedance among the gate's roughly 30 cells.
- **The shape argues against a uniform per-instruction cost.** Text CPU rises only at 8T (1.021) and 10T (1.021). It is flat at 1T (1.003) and at 12, 16 and 20T (1.003–1.007).
- **The CI open-route diagnostic** (text 1T 1.024 on a Xeon 8573C, which has no JCC erratum) also measures code text that does not run the walk. It is the same layout-class signal, not corroboration of the walk hypothesis.
- **Consequence for the repair claim:**
  - Option (a), a `lanes::fits` row threshold, leaves text's executed code unchanged. Any text change it brought would be another layout draw.
  - Option (b), a revert, removes Wikidata's measured −7..−11% at 8–20T to fix a cell the change does not execute.
  - A credible repair has to address layout sensitivity itself, for example by keeping the hot scanner and fallback functions at fixed alignment in both arms. Or it has to show on the i9 that the cell is not reproducible.
  - Repeating d025effb to chase a pass stays off the table under §3.5.

## Recipe defect, separate

- **Pinning failed.** `bench-release-preflight` builds in a tree without v0.5.22's git objects, so #1740's text pinning silently falls back to the checkout's tree.
- **Each release's preflight measures a different text corpus,** each release's own source. A paired run stays valid, but cross-release comparability is lost.
- **The warning only goes to `console.log`.** `inputs.txt` records the digest but not the fallback.
