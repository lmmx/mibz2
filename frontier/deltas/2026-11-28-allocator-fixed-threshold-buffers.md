claim: allocator-fixed-threshold-buffers
by: claude-code
outcome: done
evidence: b4135e21 (#1398); src/block.rs:434, src/stream.rs:142/161, src/python.rs:1555 on master c32c74f

**What was asked:** consolidation (brief, ELEVATED: idea backlog over target): admit, narrow, merge or rest this idea.
**What I found:** the idea bundled two changes from #1192's dissection. Axis A, `Seq::read_to_end` decoding straight into the caller's `Vec`, has landed as #1398 (`b4135e21`, in the 0.5.19 candidate): `-6.3%..-6.6%` wikidata `Seq` `read_to_end` CPU, which matches the dissection's `-6..-8%`, and `-50%..-62%` on `runs`/`onebyte`. Axis C is still open on master: `read_item_with_scratch` returns `Item::End(u32)` and drops the `syms` `Vec` it was handed (block.rs:434); the scanner then starts from `Vec::new()` (stream.rs:142, :161), and the Python decompressor does the same (python.rs:1555). Its measured gain under a fixed mmap threshold (`-32..-36%` multi-stream scan CPU, `-6.7..-8.6%` t=1 decode) still stands untested on macOS.
**What changed:** narrowed, not dropped. Title and question now cover only the `syms` hand-back; `owned_paths` drops `src/read.rs` (no longer touched) and adds `src/python.rs` (same pattern). Stop test untouched (still to be frozen by the taker). Remains `idea` at P3; it changes `src/`, so it waits for the 0.5.19 candidate to validate.
**What's next:** the taker can make `Item::End` carry the buffer back (e.g. `End { crc, syms }`) at all three call sites, then freeze the existing stop test's paired runs. Multi-stream inputs only.
**Caveats:** I measured nothing; the numbers are #1192's and #1398's.
**Incidents:** none
**Utility:** 1 | removes a done half from the backlog so the remaining idea is takeable without re-deriving which part shipped.
**Enjoyment:** n/a. **Strain:** 1.
**Most enjoyed:** none. **Friction:** `claim` failed until a repository-local git identity was set; the message said so plainly.
**Retain obligations:** 3d4becabba6a | narrowed to the syms hand-back; the read_to_end half is done by #1398.
