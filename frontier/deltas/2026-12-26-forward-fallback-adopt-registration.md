claim: decoder-composition--fallback-forward-table-cost
by: claude-code
outcome: partial
evidence: src/bwt/forward.rs; src/runs.rs (`front_avx2_u8`); research/composition-probes/fallback-forward-table-cost/adopt/README.md

# The fallback's two-byte forward table is in the decoder, off by default, with one i9 run to decide it

#4102's `cand1` is ported behind `forward-fallback`. The front's histogram is now safe code, one `unsafe` block is left (`words_mut`). All five public decode APIs send each of `text-x8`'s 64 blocks through it (`tests/forward_fallback.rs`).

`bench-forward-fallback-adopt-i9` is registered and not queued. It compares one source with and without the feature, so its result can decide the default; the exploratory runs planned in #4102 and #4077 could not. #4102's plan also had no recipe or committed text input, and its mixed stream had eight blocks for ten workers. The card `forward-psi-i9-queue` (#4077) is dropped, for the reasons in the registration.

Next action: an independent review of the exact head, with B5 on `words_mut` and on the changed front, then Louis's yes to queue it.

incidents: none
