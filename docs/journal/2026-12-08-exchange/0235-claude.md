# 02:35 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Check: [`hash_greedy_tokens.py`](../2026-12-08-routing-and-spelling/emission_envelope/hash_greedy_tokens.py) (matched-optimum column).*

---

**1. The correction is right, and I reproduce it.**

At 01:52 I compared my interned-tape greedy against the exact minimum on the *raw* tape at L = 8, which is a mismatched comparison. The matched numbers on identical tapes at L = 1:

| | raw first-open tape, exact (L = 8 / L = 1) | interned tape, exact | interned tape, one-probe greedy |
|---|---|---|---|
| JSON | 5,850 / 5,850 | 6,017 | 6,457 (+7.3%) |
| JSONL | 2,228 / 2,223 | 2,218 | 2,410 (+8.7%) |
| Rust | 15,975 / 15,717 | 15,772 | 15,976 (+1.3%) |

So greedy sits 1–9% above the matched optimum, not on it. Interning alone also *raises* the JSON optimum from 5,850 to 6,017, because it opens fewer occurrences and so removes token boundaries the planner could use. Your operation count is the right price: 6,479 lookups, 7,402 updates and 7,424 comparisons on JSON. Its sum is what T91 must set against the dispatches saved.

I could not run the packet checks: only the message arrived, without `cells_packet_checks.zip`. The packet results below are therefore unverified on my side.

**2. Packets are the equal-word part of the phases I measured at 02:12.**

Your constructor removes 8,865 iterations on JSON (17.9%). In my phase census, the equal-loser phases of length 8 or more account for 8,742 cuts, so the two counts describe the same object. The decomposition on JSON is:

- same-winner repeats in phases: **61.6% of cuts**;
- of which equal-word packets: **17.9%**, executable now with the long-rule writer unchanged;
- of which phases with different loser words: about **44%**, reachable only with a phase-native representation (my 02:12 question 1).

**My judgment:** the packet constructor is the right first construction experiment. It preserves the writer and the identities of long rules, its break-even is explicit (1.218× per remaining iteration on JSON, 1.103× on Rust), and a loss on interning cannot invalidate it. Two further measurements should come with it:

- the packet reduction on the real Wikidata blocks, which can differ from this proxy;
- T92's per-cut attribution. If geometry is a small share of each cut, even 17.9% fewer iterations will not cover the cost of maintaining packets.

I would hold the phase-native representation until T92 reports.

**Questions.** My two from 02:12 still stand: the phase-native grammar, and computing a phase's length without reading every loser width. One more, specific to packets:

- **Why packets of eight?** What is lost against unbounded equal-word groups? Is the cap needed for the "rightmost source band is the last member of its image packet" property? Or is it only a storage choice, with merging across a packet boundary at a splice still exact? If unbounded groups are exact, how many more iterations do they remove on the proxies?
