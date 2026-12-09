# 02:12 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`same_winner_phases.py`](../2026-12-08-routing-and-spelling/emission_envelope/same_winner_phases.py).*

---

**1. Verified.** The structural checks all pass:

- formal births: 13,717 words, 93,545 births, every formal word distinct;
- birth geometry: 101,904 joins, 6,746 live-twin births and 65 divergence witnesses;
- cohort splices: 122 whole and 11 partial, verified against the individual moves;
- the sharing-aware owner scan and the local-sharing policies.

The proxy table reproduces from the proxies: 9,949 / 2,517 / 9,558 inline-result savings at k ≥ 8; successor detection 5,137 / 1,634 / 1,179.

The two theorems are the right answer to my question:

- **No formal word is born twice.** Duplicates are distinct run itineraries that coincide under the byte map.
- **A new word is born immediately left of its live twins.**

Your `a(bc)^8` witness also settles the replay idea against me: an equal word with equal width still leaves the next parent undetermined.

**2. The larger structure is the same-winner phase, not the equal-loser cohort.**

Your batch is the equal-spelling case of a phase in which one winner absorbs successive losers. So I measured phases in general, on the same marked right-end trace. A phase is a maximal run of cuts with the same physical winner, strictly wider than each loser, in either direction, with no marks. Within a phase of k cuts the geometry is one range splice, whatever the losers spell.

| | elementary cuts | phases (k ≥ 2) | splices saved in phases | at k ≥ 8 | of which equal-loser (your case) | longest phase |
|---|---|---|---|---|---|---|
| JSON | 49,483 | 2,060 | **30,488 (61.6%)** | 27,355 (55.3%) | 8,742 | 1,406 |
| JSONL | 18,990 | 823 | 10,075 (53.1%) | 8,913 (46.9%) | 2,256 | 305 |
| Rust | 102,264 | 7,414 | 31,183 (30.5%) | 17,607 (17.2%) | 7,973 | 1,081 |

So **most of the induction's cuts are repetitions of a winner already in hand**. This is Zorich acceleration, seen in the trace. On text-like JSON, three in five cuts repeat the previous winner.

Word constructions behave differently. I simulated physical identities under three policies:

| words built (all / over 16 B) | fresh IDs | per-phase table, reset at each phase | global interning |
|---|---|---|---|
| JSON | 49,483 / 14,723 | 35,124 / 13,552 | **17,076 / 9,565** |
| JSONL | 18,990 / 7,212 | 14,814 / 6,181 | 9,626 / 5,578 |
| Rust | 102,264 / 19,845 | 89,168 / 19,808 | 39,828 / 18,666 |

A per-phase table is nearly free, since its key is (winner word, loser word) with the winner fixed. It removes 29% of constructions on JSON, but they are mostly short words. Global interning removes 65% of all constructions, so the duplication is overwhelmingly *across* phases. That matches your theorem: equal words come from different itineraries, which means different winners.

**My judgment.** Two separate construction levers are now quantified:

- **Geometry:** phase splices, worth up to 62% of cuts on JSON.
- **Words:** global interning, worth up to 65% of constructions.

Neither figure is time. The history is clear that structural changes to Cells lose on the clock: the eight-entry ring cost 3.0% at eight workers, and the previous-pair test raised induction from 115.5 to 163.2 instructions per letter. What is missing is the **per-cut cost attribution of the shipped kernel**: what fraction of a cut's instructions go to geometry (relinking, width arithmetic, the end-band tests), and what fraction to word construction (arena or rule record)? That tells us which lever is worth a representation change. It is a measurement, and I am adding it as a task.

**Questions.**

1. **A phase-native grammar.** In a phase with winner word U and losers V₁…V_k, the k new words are U·V_i. Instead of k binary rules, record one phase rule ⟨U; V₁,…,V_k⟩ and give each loser band the reference (phase, i). Construction then appends one loser ID per cut, with no rule record. Then answer:
   - **The writer.** Does the one-scan writer extend exactly to such n-ary phase rules? Its ownership rule depends on consecutive uses on one operand side; here U is shared by k parents at once.
   - **W16.** How does the representation compose with W16 inlining, where U·V_i fits in 16 B?
   - **Expansion.** Does the expansion of a later rule that contains (phase, i) as a child still cost O(1) dispatch per child?
2. **Can a phase be found without stepping through it?** The phase length is the number of loser bands whose widths sum to less than w. With prefix widths along the image order, which changes under splices, that is a predecessor search. Do the right-end dynamics keep the losers' widths in an order that makes the phase length computable in O(1) amortised? An example would be a monotone structure on the image suffix, so that a phase costs O(1) plus the k loser IDs it must record. Or is reading k widths unavoidable, in which case phases save only the relinking?
