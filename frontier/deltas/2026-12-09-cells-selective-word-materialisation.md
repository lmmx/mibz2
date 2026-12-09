claim: grothendieckian-synthesis--cells-selective-word-materialisation
by: codex
outcome: partial
evidence: research/synthesis/cells-selective-word-materialisation/README.md; data/verified/; src/selected.rs

**Question:** can original Cells omit the word representation it immediately discards, with exact output and unchanged induction geometry?

**Result:** yes, but this is already implemented in current `src/cells.rs` since `1388759acf` (#383). The pre-data search missed that closest implementation. STOP as a proposed new decoder optimisation. The pending counter recipe deliberately measures the older unmodified example; its class cannot automatically transfer to current Cells or Open. No counter rule, queue, production file or existing verdict changed.

**Evidence added:** a safe checked transcription and immutable census against hash-pinned original Cells plus the LF walk: 39,758 exhaustive cases, 156 deterministic guards, 21 compressed guard blocks (15,998,642 rows), all byte-exact with matching root/marked length/steps/rule end/buffer capacity. Removed operations relative to the original example are two discarded rule stores for small cells or two factor copies for long cells; one selection branch is added. This saves 61,946,688 source-level read bytes and 161,388,352 write bytes on these guards. These are neither traffic nor timing measurements. Wikidata was unavailable.

**Disposition:** retain the executable baseline/conformance witness; no new benchmark or adoption candidate follows. The next independent question must identify an operation still present in its explicit comparator. Initial and final raw checks are retained; no unchanged timing rerun was made. Validation: standalone release build, full registered check twice around compiler-enforced unsafe-code prohibition, exact raw comparison, `frontier.py check` (0 errors, 0 warnings).

**Integration handoff:** PR #2942, branch `research/cells-selective-word-materialisation`; implementation and checks at `eb5e9d5c187ad90726b971678deab28c3c901261`. Exact-head validation is pending. Re-acquire this investigation, inspect current PR head, complete applicable checks, merge with the expected head and explicit squash message, verify merged head. Research is complete; integration is not claimed. The lease is released for independent continuation.
