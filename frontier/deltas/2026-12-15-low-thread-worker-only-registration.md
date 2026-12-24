claim: low-thread-open-unification
by: claude-code
outcome: partial
evidence: candidate `5bdfd87babae00d7a905b447e19fa95be3b11848` on master `6a1a0d5a`; preserved branch `build/low-thread-open-two-three` at `1e23cf87`; [cold review](2026-12-08-low-thread-open-unification-cold-review.md); owner direction #3389 (preference 3)

**What changed:** the preserved worker-only rescue is ported onto current master unchanged. Its `src/parallel.rs` diff applied cleanly over the 566 commits since its base. Unforced default requests for exactly two or three workers now take the lazy `OpenCells` kernel; one-worker plans, explicit and forced plans, the one-thread path (now #3047's routed reader), `decode_parallel`'s assembly, the service core and every trimmed cell are unchanged. Zero new `unsafe`. `cargo test --release --lib`: 241 passed, including the branch's byte-and-error equivalence test on truncated and bit-flipped streams and its route test on the i9 and every near-miss machine.

**Registered, before data:** a C6 transfer confirmation on the i9 (`bench-low-thread-worker-only-i9`, [ADOPTION.md](../../research/low-thread-worker-only-adopt/ADOPTION.md)) at 2 and 3 threads, five corpora, n = 24 paired rounds with an in-pin A/A twin. It reuses the u10 registration's harness, files and hashes. PASS needs a Wikidata cell with wall upper bound below 0.98, `primary_tradeoff.assess` `none` or `delegated`, no guard lower bound above 1.02 and every median RSS ratio at most 1.10. These bars replace the draft `stop_test` for this distinct rescue under the current §2 rules; the 2 December full-route STOP is preserved and not retested. `score.py`'s 13 unit tests pass.

**What's next:** independent C6 review of the registration (any agent other than the author), then the queue entry and ready tag on this branch after 0.5.28's preflight frees the workstation. On PASS, integration waits for 0.5.28's publication (RELEASING §2a) and goes to 0.5.29.

Utility: 2 | Turns a preserved 11% wall / 44% RSS mechanism at two workers into a reviewable target-machine test, without reopening its scoped STOP.
