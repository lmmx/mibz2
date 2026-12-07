# Investigation record: cross-block reuse of derived-column return words

Append-only. Registration frozen at `41906c58` (`registration.md`), base `origin/master` `42b7c1b8`.

## 7 December 2026, 23:40Z: corpus and first run (gate E failed; no metric read)

**Corpus.** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with
`bench/wikidata.py build` (431 blocks, 0 windows failed; libbzip2 and lbzip2 checks), SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Admitted 233, held out the
last 116.

**First run** (probe `de8c666d`): E0 `Σn = 104,398,845` exact. Continuity: `2,831,933`
occurrences and `422,571` distinct words against the registered `2,832,044` and `422,682`.
Gate E failed, so the probe printed no metric and none was read.

**Cause (definitional, found by reading the receipt's code, not the metrics).** The registered
expected values come from `dense-corpora-composition-tree-census` (`eval_single_fast`), whose
`k_anchor` and `sigma` use the *linear* text: when `orig_ptr`'s row lies outside `I(w)`, the
wrap-around word is split at the text boundary into two pieces (`k_anchor = k_i + 1`). Its cyclic
count `k_i` is `2,831,933`, which this probe's cyclic definition reproduces exactly. The
registration quoted the linear totals for a cyclic definition; I wrote it that way by mistake.

**Deviation (recorded before any metric).** To keep an exact independent gate, the probe now also
computes the linear words (the decoded text from `orig_ptr`, boundaries at every occurrence of
`w` and at both text ends) and gate E checks the registered numbers against them, together with
the cyclic `k_i = 2,831,933`. The frozen metrics and decision rule stay on the registered cyclic
definition; the linear metrics are reported alongside. The two differ by at most one word per
block.
