# Pandedup, k-mer spectra and flat spelling

2 December 2026 — conversation record, preserved at the owner's request.

*Editorial note: The response below retains its prose, examples, emphasis and headings. Interactive visuals are transcribed into static Markdown (the slider is represented by its formula and initial value); in-chat citations are represented by bibliographic names/links rather than UI identifiers. This is a historical transcript, not an independent verification of all source claims. The owner's subsequent clarification follows the transcript.*

---

**Yes — and I think this is a particularly well-timed encounter for our research.** There is a much more interesting crossover here than simply using k-mers to select BWT anchors, which we have already investigated.

I've read the [Pandedup repository](https://github.com/RagnarGrootKoerkamp/pandedup), including its Rust implementations of masked superstrings, minimizer-based deduplication and greedy matchtigs, alongside [Groot Koerkamp's development notebook](https://curiouscoding.nl/posts/pandedup-log/).

The central opportunity I see is **spectrum-preserving compression of our return-word dictionaries** — particularly in light of the dictionary explosion that defeated iterated OpenCells earlier today.

## 1. What is a k-mer spectrum?

A k-mer is simply a contiguous substring of length \(k\). A k-mer spectrum is the set of distinct such substrings present in a collection of sequences.

*Illustrative example, k = 3*

```text
 A C G T A C G
 └─ACG─┘
   └─CGT─┘
     └─GTA─┘
       └─TAC─┘
         └─ACG─┘

 Distinct 3-mers: ACG, CGT, GTA, TAC
```

The repeated occurrence of `ACG` only needs to be represented once in the spectrum.

Pandedup reduces hundreds of highly redundant human genome assemblies to a much smaller collection of strings preserving their distinct k-mers. Its published spectra for k=31 and k=63 are approximately 1.4 GB and 2.4 GB compressed, respectively.

The important distinction is that Pandedup preserves substring membership, not the complete original sequences.

We cannot discard sequence order or multiplicity when decoding bzip2. But **we may be able to discard redundant physical storage of the words which our permutation emits**, provided we preserve the permutation and exact references to those words.

## 2. The most interesting crossover: a flat, overlap-packed dictionary

Our existing OpenCells dictionary already deduplicates identical words. Its implementation in [`src/open/endpoint.rs`](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint.rs) uses hashing followed by exact byte comparisons.

But equality is only one form of redundancy.

Suppose three distinct return words have substantial overlaps:

```text
Separate word storage
W1 ABCDEF
W2 DEFGHI
W3 GHIJKL
18 bytes

Shared flat arena
ABCDEFGHIJKL
12 bytes + word descriptors
```

| Word | Offset | Length |
|---|---:|---:|
| W1 | 0 | 6 |
| W2 | 3 | 6 |
| W3 | 6 | 6 |

Every word can still be emitted using a single contiguous memory copy. No recursive grammar traversal is necessary.

This is important because we already tried grammar-based spelling in the [Rauzy output investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-11-26-rauzy-output.md):

| Previous representation | Cost relative to flat spelling |
|---|---:|
| SLP expansion using output copies | 1.08× |
| SLP expansion using DFS | 1.56× |

Those approaches sacrificed consumer efficiency to obtain representation compactness.

**The Pandedup-inspired alternative could provide compactness without sacrificing contiguous consumption.**

This is closely related to the idea behind Matchtigs: minimum plain text representation of k-mer sets (2023 Genome Biology research paper): arrange strings so that redundant sequence storage disappears while the representation remains directly usable, without an intervening decompression operation.

For our variable-length words, we would need an exact substring-preserving dictionary, rather than merely a fixed-k spectrum.

## 3. Could this rescue iterated OpenCells?

Possibly. There is an unusually concrete reason to investigate it.

Recall the failed [iterated OpenCells experiment](https://github.com/lmmx/mibz2/pull/2319):

| Navigation visits | Expanded spelling per block |
|---:|---:|
| −34.4% | 295 KiB |

The expanded dictionary exceeded the i9's 256 KiB private L2 cache capacity, even before accounting for other live data.

If we could preserve the contracted navigation structure while storing its emitted words as overlapping contiguous spans, we might alter that economy quite substantially.

**Hypothetical dictionary packing**

Payload reduction: 40% (initial slider value; original range 0–80%, step 5%).

295 KiB original; 177.0 KiB hypothetical packed payload; 256 KiB L2 reference line. Formula: 295 × (1 − reduction/100) KiB.

*Hypothetical packed spelling payload, excluding descriptors and other live data. Not a measured saving or a guarantee of cache residency.*

There is no guarantee that our dictionary words have sufficient overlap. But establishing whether they do is a relatively cheap census.

That is why I like this encounter: it suggests a specific intervention into an obstruction we have actually measured.

## 4. Minimizers offer another direction entirely

Pandedup's initial deduplication uses minimizer-defined phrases, rather than attempting to enumerate and process every individual k-mer independently. It also exploits known reference matches to skip redundant phrase processing.

This is relevant to our earlier selective-contraction experiments.

We discovered that covering 83% of output bytes using frequent k-grams was not equivalent to eliminating 83% of the costly navigation visits.

Perhaps we should combine three different principles:

- **Minimizer geometry:** choose anchors with controlled spacing along the sequence.
- **Residual expenditure:** favour anchors or shortcuts that eliminate actual expensive OpenCells visits.
- **Transport geometry:** prefer anchors whose BWT intervals admit inexpensive construction.

The resulting selector would be neither purely frequency-based nor purely geometric. It would select computationally economical phrases.

There is already a related connection between BWT construction and [prefix-free parsing](https://pmc.ncbi.nlm.nih.gov/articles/PMC6534911/), which divides text into overlapping variable-length phrases using content-defined boundaries.

Our earlier literature work recognised that connection. The new question is whether we can acquire suitably selected phrase boundaries cheaply from the compressed permutation itself, without first reconstructing the text.

That last condition is essential.

## 5. A remarkable conceptual parallel

The matchtigs algorithm sometimes deliberately repeats k-mers in order to obtain a smaller overall representation.

Think about how closely that resembles what we have just discovered in MIBZ2.

| Bioinformatics | Our decoder |
|---|---|
| Repeating a k-mer can reduce overall storage | Retaining more rows can reduce overall construction work |
| Overlapping words can share physical storage | Contracted words might share a flat spelling arena |
| Minimum representation size depends on relationships between sequences | Minimum execution cost depends on relationships between computational stages |

Both are cases where minimising the number of individual elements is not equivalent to minimising the cost of the resulting assemblage.

## 6. What I would actually investigate

Given our current token expenditure, I would not launch another swarm for this. I would introduce it as a small set of circulating research conjectures, allowing an existing or future participant to encounter it naturally.

| Offshoot | First inexpensive discriminator |
|---|---|
| **Overlap-packed spelling** | Measure suffix-prefix overlaps and substring containment in real Open² dictionaries |
| **Spectrum-guided phrase selection** | Compare minimizer-defined anchors against frequency-ranked anchors on residual visits, fragmentation and discovery cost |
| **Incremental flat-span construction** | Determine whether shared word spans can be established during endpoint induction, rather than by an expensive post-construction pass |
| **Cache-aware superstrings** | Optimise overlap packing for hot-word locality, not merely minimum total bytes |

The third is especially important. Pandedup operates on a vastly different amortisation regime: it constructs a reusable representation for subsequent searches. We construct and consume our dictionaries during one decode. A sophisticated graph algorithm could easily cost more than it saves.

I would therefore start with the oracle question: **if we had overlap-packed dictionaries for free, would the previously defeated contracted consumer become faster?**

If not, we stop there. If so, we have a measured budget within which to devise the constructor.

I couldn't retrieve the presentation slides themselves, but I was able to inspect the author's notebook and actual repository source. I also checked our earlier spelling experiments; these suggestions are intended to be distinct from simply retrying SLP emission.

I haven't committed these new offshoots yet.

Of all the potential crossovers here, **the overlap-packed flat dictionary is the one I find most compelling**. It potentially reconciles compact symbolic computation with the extremely efficient contiguous spelling machinery we already possess.

---

## Subsequent owner clarification

"hey now, nothing that is relevant should be ruled out."

The transcript's "If not, we stop there" describes a possible economical decision about a particular tested implementation and cost model, not a rule that excludes a research direction. An oracle obstruction may motivate a transformed representation, changed interaction, a different acquisition route or a different use of the same mathematical operation. Relevant alternatives remain available to independent participants. The four offshoots are examples, not an exhaustive list or an assigned sequence. No new acceptance bar, closure rule, task assignment, priority, budget, launch or extra procedure follows.

Original encounter: [presentation slides](https://curiouscoding.nl/slides/pandedup/slides/#/sec-title-slide), [Pandedup source](https://github.com/RagnarGrootKoerkamp/pandedup), [HPRCv2 spectra](https://zenodo.org/records/23548656). The repo's source and README were read directly in the conversation; presentation contents were not established. The source's probabilistic hash-only deduplication is not sufficient for MIBZ2's exactness contract. The transcript's analogy is a research conjecture, not a transferred result.
