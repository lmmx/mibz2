# Sharing on the two sides of an island boundary

[Independent inverse-design supply](https://github.com/lmmx/mibz2/tree/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0/research/inverse-floor) · [Paid projection](../injections/PROFILE.md)

This is a valuation on the **supplied dense orbit**, using the actual
coded blocks. It does not solve discovery. Work on the whole finite
pre-RLE lap. A letter is wide when the L run of its step has original
length greater than t. Remove maximal wide stretches of length at least
k. There is one extra literal piece for the ends, possibly empty. No
extra step is forced at the primary. In particular the counts here
differ slightly from the native constructor's. The other investigator's
t=8,k=8 cell with all 431 blocks is recovered exactly. There are
1,909,096 literal pieces including the end fragments, 25,333,247 literal
letters, 184,373,310 wide letters, and 13,756,884 bytes to store each
distinct removed word once per block. Spelling each distinct literal
piece once still needs 19,706,353 bytes.

On the 233 large blocks, x1, here are the literal runs between removed
stretches. Trie columns count nonroot vertices of the ordinary one-byte
trie of the **literal** pieces in forward or reverse order. They are
neither size in bytes nor execution prices.

| t | k | Pieces | Letters | Distinct | Distinct bytes | Trie | Reverse trie |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 16 | 1 | 4,894,907 | 26,567,574 | 892,328 | 15,102,028 | 11,934,792 | 12,811,178 |
| 16 | 8 | 2,286,771 | 34,243,679 | 734,634 | 22,655,743 | 17,005,006 | 19,051,574 |
| 8 | 1 | 3,652,692 | 20,390,392 | 897,473 | 14,048,277 | 11,323,660 | 11,845,475 |
| 8 | 8 | 1,908,898 | 25,324,352 | 707,603 | 19,697,458 | 15,861,133 | 16,570,891 |
| 4 | 8 | 1,632,492 | 20,944,393 | 691,476 | 17,690,113 | 14,664,336 | 15,169,425 |
| 1 | 8 | 1,204,770 | 14,069,298 | 625,534 | 13,325,460 | 11,552,328 | 11,921,011 |

Removing whole-phrase duplicates from the literals at t=8,k=8 saves
5.63M stored bytes, before charging IDs, ordering and acquisition.
The first-byte trie still has almost 16M vertices, exceeding even the
number of original runs. Meanwhile those same 184M removed letters
form just 1,010,683 intervals in F and 1,066,240 in L. They leave
14,363,334 continuous pieces of inverse LF on the complement when we
ignore letter differences. Those pieces are maximal adjacent arrows
with adjacent images in order. Their number describes a specific
choice of observation. It is no lower bound on an evaluator.

This asymmetry favours keeping the removed words as an action and
treating the literals as an **order problem**. A subsequent experiment
asks whether the order of *production* of the links gives long enough
partial words on its own. Another question is which consequence of a
set of partial words is worth computing at all, given the price of
[ordering and consuming the original words](../replication/PLAN.md).

[Program](census.cpp), [ledger](census.csv), [totals](totals.py).
Use g++ 14.2 with the same trusted fixtures as the rest of the inquiry,
w from [the diagonal replay](../diagonal/replay.sh). Run here.

~~~sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt census.cpp -o "$w/census"
"$w/census" "$w/blocks" | diff census.csv -
python3 totals.py census.csv
python3 totals.py census.csv all
~~~
