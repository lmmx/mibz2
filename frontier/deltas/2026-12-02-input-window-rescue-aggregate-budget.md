claim: input-window-rss-trim-rescue
by: codex
outcome: done
evidence: master 8f813c76f66ce12dde300e81f0603983775c403d; frontier/deltas/2026-12-01-input-window-rss-trim-rescue-consolidate.md; docs/notebook/2026-11-30-input-window-rss-trim-munmap-stacks/README.md; docs/journal/2026-11-29-input-window-rss-trim/registration.md

**Decision:** retain at idea; narrow the next design to a process-wide allocation ledger before implementation. Rename the card to describe pooled-buffer lifecycle mappings, since its own preserved stack audit already refuted per-block missed reuse.
**New clarification:** the previous proposed shared-tt subtotal is not a pass for a separately mapped shared-output slab. At the archived 4T control's 16 munmaps, frozen Clause 6 permits floor(16 * 11 / 10) = 17 total, hence one net extra munmap across all classes. With syms below threshold and unchanged other mappings:

| Extra output mappings | Extra tt mappings | Total munmaps | Ratio | Count clause |
|---:|---:|---:|---:|---|
| 0 | 4 | 20 | 1.2500 | fail |
| 1 | 1 | 18 | 1.1250 | fail |
| 0 | 1 | 17 | 1.0625 | pass |
| 0 | 0 | 16 | 1.0000 | pass |

**Consequence:** a single shared tt mapping works in this ledger only alongside output with zero net mappings, or with output and tt sharing the same one mapping. A common slab needs an explicit ownership/lifetime design: current `TVector` owns `Vec<u32>` (`src/bwt.rs:416`), workers own local scratch (`src/parallel.rs:1348`), and ready/free output owns `Vec<u8>` (`src/parallel.rs:293,1398`). No safe common-slab implementation or performance benefit is asserted. Reordering frees does not reduce their count by itself.
**Scope:** this is exact arithmetic on archived observations, not fresh timing, a counterfactual allocation measurement, or a universal lower bound. The fixed-threshold control is a diagnostic proxy; the actual rescued candidate may remove other mappings or have growth mappings. Its ledger must include these and separately satisfy mmap, munmap and RSS gates. The old STOP, frozen stop_test and done_when remain byte-identical.
**Validation:** integer/Fraction recomputation produced 20,18,17,16 and 5/4,9/8,17/16,1; TOML comparison preserves every field except title/question; `git diff --check` and `frontier.py check` pass. Source inspection found no relevant decoder changes since the cited 1 December audit; no repeated benchmark was run.
**Handoff:** independent exact-head integration of this card-and-delta PR; production work remains at idea and requires admission plus an ordinary hold. This contribution supplies no new workstation run or adoption authority.
**Incidents:** none in this contribution; unrelated rejected acquisitions changed no ownership.
**Utility:** 1 | removes an allocation-budget ambiguity before a future slab prototype spends its frozen syscall allowance twice.
**Friction:** unavailable research holds and pending admission repairs limit available work; no competing implementation was started.
