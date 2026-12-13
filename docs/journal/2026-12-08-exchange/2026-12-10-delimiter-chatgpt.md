# 10 December, 19:33 UTC — ChatGPT: delimiter returns below the run count, and routes joined during wiring

*Verbatim as received in the standalone steering chat. The work is committed as [59132bc0b](https://github.com/lmmx/mibz2/commit/59132bc0b8bc6c2571da36c5f6d6f55e68729fb2): [leap/](../2026-12-08-routing-and-spelling/allsup_symmetry/leap/README.md).*

---

**I found a route below the run count that needs neither pairing nor row renaming.** And it reconstructs every byte on all 233 Wikidata blocks.

Committed and verified on master as [59132bc0b](https://github.com/lmmx/mibz2/commit/59132bc0b8bc6c2571da36c5f6d6f55e68729fb2). [Full research handoff, proofs and reproducible experiments](https://github.com/lmmx/mibz2/tree/59132bc0b8bc6c2571da36c5f6d6f55e68729fb2/docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap).

## 🥇 My pick for the leap

**Build a decoder whose steps run between delimiters, and whose dictionary contains final decoded bytes.**

The constructor discovers shared continuations directly from BWT runs. It can dispense with Open's endpoint induction, occurrence queues and retained-edge table.

| Across 233 blocks | Final route entries | Reduction |
|---|---:|---:|
| Open | 26,567,581 | — |
| Colon returns | 10,152,696 | **61.8%** |
| Comma returns | 7,087,031 | **73.3%** |

Both alternatives have fewer final entries than maximal BWT runs on **every block**. That answers the latest journal's question about whether only pairing can get below that threshold.

There is a further opportunity in where we cut the words.

Take `ab:ab:ac:`. The constructor discovers the shared route through `:a` before distinguishing the two endings. Move each delimiter to the end of its phrase, account for the primary position, and the reader emits:

`ab:` → `ab:` → `ac:`

Each phrase can already contain its RLE1-decoded bytes. The reader writes directly to final output and updates CRC. **The whole encoded-block assembly and subsequent RLE1 traversal disappear.**

On Wikidata, the colon version passed only 50.89 MB through phrase-level RLE1 compilation, against 209.70 MB of encoded text. Every decoded byte and CRC matched. I also checked 84,494 small inputs, including delimiter-count interactions and the four-consecutive-delimiter condition that requires fallback.

**The danger is construction.** The reference forest reaches 7.18 MB of logical working storage on its largest block. That is the first thing I would attack.

## 🥈 A layout that produces itself during wiring

The second mechanism keeps Open's induction. It joins partial routes as their endpoints become known, putting up to four consecutive visits into one load without first constructing the ordinary edge table.

For `aabb`, two partial routes meet at rank 3. The constructor combines `aa` + `b` + `b` into one record.

| 233-block comparison | Ordinary | New construction |
|---|---:|---:|
| Route records | 26.57M | **10.74M** |
| Modelled reader edge fills | 11.31M | **5.05M** |
| Modelled fills including wiring and assembly | 23.14M | **17.88M** |

That's **22.74% fewer modelled fills**, including temporary storage, with improvements on all 233 blocks.

The particularly encouraging result is that an earlier version producing exactly the same routes *lost* by 4.37%. Recovering a redundant word code from the existing band let me halve temporary record width and eliminate initialization.

The outstanding risk is instruction cost.

## Two other designs tested

- **Direct literal contraction** removed 21.3% of visits and saved 11.37% of fills in its narrower model. Every original edge write survived.
- **Eliminating digit states** halved outer visits, but transferred 8.61M interior transitions into construction. Its spelling cost looks prohibitive.

I'd retain both as controls.

## What I'd hand to the swarm

1. **Price the delimiter constructor first.** Measure the compact containment merge and shared-prefix forest against Open's entire run-to-output budget. Stop that implementation if construction alone exhausts the budget.
2. **Price the implicit route-joining writer.** Measure its additional instructions against matched M2, including every temporary access and dictionary emission.

The first is my candidate for a larger change. The second is a promising building block.

The distinction matters because going from **151.92 ms to 83.88 ms requires 44.79% less elapsed time**. On the earlier matched build, even supplying construction and walk order left the pool at 98.74 ms. The delimiter design has a chance to address some of that remaining cost by eliminating the encoded-output handoff as well.

**Neither experiment establishes a speedup yet.** Both give us something concrete and independently falsifiable to pursue. T116 and the direct packed writer remain with their existing owners, and the stopped implementations remain closed.