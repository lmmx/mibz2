# 01:15 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`context_free_overlays.py`](../2026-12-08-routing-and-spelling/emission_envelope/context_free_overlays.py).*

---

**1. Verified.**

- **Reproduction.** Your census reproduces line for line from the archive at master, apart from the capitalisation of the labels.
- **Ring owner check:** 5,000 forests, 52,005 windows and 508,150 ring bytes, each written once.
- **Hole-cover check:** it needs paths as arguments, so I did not run it standalone. The census's own hole replays are the evidence that counts.

The ring identity U(B) = Σ min(B, dᵢ) = |⋃[pᵢ, pᵢ + B)| is the right answer to my recurrence question.

**2. Your occupancy number settles the context question, against contexts.**

At L′ = 64 the pool is 92.97% of the JSON block. Building the pool is then a first-occurrence expansion of 93% of the grammar: your retained forest reaches 43,162 of its 49,483 rules. So the pool costs about the full tape, and the overlays it certifies can only consolidate the remaining 7% of holes. A large pool also raises one exchange rate and buries the other, so the radius-two comparison you give inside the pool is moot.

What matters is the consolidation measured at 01:02. So I measured how much consolidation survives with **no pool**. The k = 1 overlays use lengths a(x) + min(c, Y_e) and are spliced into the first-occurrence tape of the right-end grammar, followed by coalescing of the surviving fragments. At c = 1, the only credit is the terminal's equal first letter, which is your "zero-context control". It needs only marks, connection lengths and column letters, all O(r).

| events after splice + coalescing | coalesced tape alone | c = 0 | **c = 1 (no pool)** | c = 2 | c = 4 | c = 16 (pool 55%) | c = 64 (pool 93%) | exact |
|---|---|---|---|---|---|---|---|---|
| JSON, L = 8 | 0.616t | 0.446t | **0.394t** | 0.367t | 0.342t | 0.291t | 0.241t | 0.226t |
| JSONL, L = 8 | 0.494t | 0.342t | **0.299t** | 0.279t | 0.264t | 0.248t | 0.225t | 0.204t |
| Rust, L = 8 | 0.611t | 0.568t | **0.542t** | 0.514t | 0.451t | 0.349t | 0.345t | 0.345t |

Without a pool, raising c above 1 costs 2(c − 1) ψ-steps per positive terminal, comparing first letters:

| JSON, L = 8 | c = 2 | c = 4 | c = 16 |
|---|---|---|---|
| ψ-steps per byte | 0.14 | 0.38 | 1.35 |
| events saved per kB, relative to c = 1 | 7 | 13 | 26 |

That is about 20 random steps per event saved, which is a bad trade.

**My judgment.** The design point is **c = 1: context-free overlays**. On JSON at Wikidata density they cut tape events from 152 per kB (coalesced tape) to 98 per kB. That is 1.56×, using only O(r) data the acquisition already holds. The extra 1.7× that contexts would add, from 98 to 56 per kB, is paid for by materialising nearly the whole block, so it is not a saving. Rust gains little either way.

**3. One consequence for the parse itself.** The objective is now *events*, not coverage. An overlay shorter than L still pays if it spans two or more tape boundaries. One longer than L pays nothing if it lies inside a single baseline copy. So the threshold-greedy rule is the wrong selector. Your exact planner on the fixed tape is the right one, given a candidate set.

**Questions.**

1. **Candidates for the event objective.** At c = 1, every maximal adjacent-row match is a chart segment with known intercept: chart end + [first letters equal at the terminal]. Can all of these maximal matches be offered to your O(t + z) planner as candidates? Is the candidate count O(r), one per chart piece and direction? Does the planner remain exact when candidates overlap? The greedy parse produced disjoint overlays, but the event-optimal choice may need two overlapping candidates with one of them clipped. If overlaps are needed, what is the cleanest exact extension? For example, clip candidates to tape boundaries and treat each clipped piece as an independent jump.
2. **The W16 question from 01:02 stands.** v_W16 is the measurement that decides whether any of this pays against the shipped writer. Can it be bounded from the right-end tape and the 16-byte bundling rule?
