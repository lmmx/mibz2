# Bounded check: a constant-size interval refinement can demote a long word

Synthesis of `ac5d17e6`'s context-dependent k-gram split and `9551bcd9`'s construction accounting, frozen before the new finite check.

Hypothesis: for every integer q >= 2, the primitive cyclic binary string
`0^(q+1) 1 0^q 1` has, under the existing finite checker's BWT/FL convention,
return words `[0, 1 0^q, 1 0^q]` for anchors `{orig_ptr} union I(1)`.
Adding I(01) introduces exactly one anchor and changes those words to
`[0, 1 0^(q-1), 0, 1 0^q]`. Thus nonliteral one-use dictionary bytes U1
rise from 0 to `2q+1 = n-2`, and distinct nonliteral dictionary bytes rise
from `q+1` to `2q+1`. The proposed symbolic proof uses the unequal zero gaps
and the different successor of the two equal return words.

Check q = 2..128 independently through the existing exact BWT/FL helper,
including single-cycle traversal, exact word lists, anchor increment, U1,
and dictionary size. No new timings, corpus runs, decoder prices, or
acceptance decisions. Any mismatch withdraws the universal claim and is
preserved; the earlier finite witnesses and frozen product verdicts stand.

Also audit the new archived v6 baseline COLD log and multi-interval census
from their immutable source commits. Arithmetic on phase medians is a
conditional cost ledger, not measured counterfactual timing or a bound on
an implementation that changes multiple phases. Do not time v6 again.
