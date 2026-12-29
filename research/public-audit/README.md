# Public documentation audit · checkpoint 08

[Audit ledger](LEDGER.md) · [How the author explains](PRACTICE.md) · [Evidence crosswalk](EVIDENCE.md) · [Decision register](inventory/decisions.tsv) · [Patch series](patches) · [Replay](REPLAY.md)

**Paused after the stage overview and Huffman review.** These are proposals in an isolated research copy. No public page, released package or decoder on the main branch has been changed. The public source under review is [cb1d3f1b](https://github.com/lmmx/mibz2/tree/cb1d3f1beb1ce35c269798c526f4488a40e6f488). Its public sources matched the observed deployed revision. The shipped reference is [0.5.39](https://github.com/lmmx/mibz2/tree/5678c94bf682455c91e78ab06d4fd605a5ea2119), checked against the [published artifacts](evidence/published.txt). The later master tip 44072e6c changed no page or decoder in that comparison.

## Read the candidate

1. **Decide what the caller needs back.** [README](review/entry.md), [first use](review/start.md), [choice of API](review/selection.md), [verification and reference](review/checks.md). Start with the lifetime of the output. Keep the distinction between reading one block, exhausting a stream and returning a complete value. A valid block can be followed by an invalid trailer. Patches 01, 02, 06–08, 11 and 12 include runnable examples and the changes needed to keep the package and site consistent.
2. **Give the reader a reason to care about the order.** Patches 03, 09 and 14. Begin with the small block, show the equality that selects the right row, then show why a shortcut needs both a destination and a spelling. [Join](figures/join-six.svg) · [first return](figures/return-order.svg) · [three matches in two blocks](figures/marker.svg). Keep the authored thread and film intact.
3. **Keep a result attached to its experiment.** Patches 04, 05, 10, 13 and 15. [Overview decisions](review/stage-map.md) and [generated tables](patches/15-stage-evidence.patch). Separate inferred counts from executed paths, rates from latency, experiments from default dispatch and conditional theorems from Rust behaviour. For example, the cycle split is for 0.5.33 and the recent front can bypass an entire pass.
4. **Read the bits.** [Huffman decisions](review/huffman.md) and [patch 16](patches/16-huffman.patch). Look at ten bits, use eight, meet the same two ones again. Try the [actual stream](evidence/abc.bz2). Then see what the stage has yet to do before there is a column. The same patch clarifies the linked experimental elimination table.

![Two views of the same eighteen bits. The upper window consumes three codes of lengths three, two and three. The lower window starts with the two ones that are still available.](figures/lookahead.svg)

A filled cell is a one. The first window reads `1101011011`. The brackets give `110`, `10`, `110`. The next bit decides between `110` and `111`. Here it gives the end. [Source of the drawing](bit_window.py) · [independent checks](evidence/symbols.txt).

These are reading groups. **Apply the 16 patches in numerical order.** A later patch can refine an earlier one. [Verification](evidence/series.txt) records each SHA-256 and the cumulative tree. The candidate passed [render and link checks](evidence/render-16.txt). See the [unit and integration logs](evidence/tests.txt) for the host-topology failure, including isolated reruns.

## What the inventory means

[Files](inventory/files.tsv) lead to [edition](inventory/edition.tsv), [dated material](inventory/dated.tsv), blog [October](inventory/blog-10.tsv), [November](inventory/blog-11.tsv) and [December](inventory/blog-12.tsv), [assets](inventory/asset.tsv), [Python](inventory/python.tsv), [Rust candidates](inventory/rustdoc-candidates.tsv) and [Lean](inventory/lean.tsv). Compare with the observed [site](inventory/deployment.tsv), [Rust surface](inventory/rendered-rust.tsv), [Python surface](inventory/rendered-python.tsv), [Lean surface](inventory/rendered-lean.tsv) and [media](inventory/media.tsv). The files include repeated sentences, compound statements, markup and non-public source comments.

The [join](inventory/review-index.tsv) links 46,800 source units to **216 written decisions**. Only 592 units currently intersect a decision span. A span can concern part of a paragraph or several rows. This is a locator, **not a claim-completion percentage**. A blank is unadjudicated in that register, even where another evidence sheet has a useful result. A record decision locates a report. It does not certify its mechanism. A successful sample says what happened on that input and build.

The **remaining review** includes the other seven stage narratives, the rest of the concepts, background and benchmark pages, the dated archive and blog, generated language surfaces, visual and interactive assets, and the links between them. Some tables, examples, signatures, assets and proof dependencies there have already been checked. The remaining material has no blanket sign-off. No reader study, new i9 timing run or end-to-end proof is claimed.
