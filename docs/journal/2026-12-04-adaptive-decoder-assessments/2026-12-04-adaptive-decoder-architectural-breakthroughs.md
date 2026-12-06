Yes. Having looked more closely at the other investigations, I think there are **at least three substantial architectural ideas with a credible chance of becoming wholesale improvements**, independently of the U9/U10 synthesis.

The most interesting one is arguably the ability to predict the appropriate inverse-BWT algorithm before performing Huffman decoding.

## 1. Predictive decoder routing from block headers

[Investigation #2483](https://github.com/lmmx/mibz2/pull/2483)

This is potentially a fundamental improvement to how mibz2 decides which decoding algorithm to use.

The discovery is that information already present in the bzip2 block header can predict structural properties of the decoded block without actually decoding its symbols.

| Late routing | Predictive routing |
|---|---|
| Huffman decoding | Inspect block header |
| ↓ | ↓ |
| Inspect decoded structure | Select decoding path |
| ↓ | ↓ |
| Select inversion algorithm | Execute specialised path |

*Conceptual difference: make the routing decision before committing to costly decoding structures.*

The agent tested this across 622 blocks and 13 corpora. The header-based rule preserved every Wikidata Open-admitted block while correctly bypassing Open construction on nearly all ordinary text and source-code blocks in the test corpus.

Combined with its worker pool, it achieved:

- Approximately **27–29% less Wikidata decoding time** against its shipped research control.
- Approximately **18% less parallel text decoding time**.
- No detected valid regressions in its 26 corpus/build comparisons.
- Substantially lower peak memory consumption.

These are VM results, but they represent broad improvements rather than an isolated fast path.

**My assessment: very high architectural potential.** This could become a general principle of mibz2: use the compressed representation to select the computational strategy before doing the expensive work.

## 2. Zero-replay transition between inversion algorithms

[Investigation #2438](https://github.com/lmmx/mibz2/pull/2438)

This is a complementary idea.

Suppose the decoder begins constructing the specialised Open representation but discovers partway through that the block is unsuitable. Instead of discarding that work or replaying Huffman decoding, the agent devised an exact in-place conversion into the alternative representation.

```mermaid
flowchart TD
    A[Begin specialised decoding] --> B[Discover Open is unsuitable]
    B --> C["Exact in-place representation conversion<br/>Zero replay · Zero additional heap"]
    C --> D[Continue with fallback algorithm]
```

The significance is that speculative algorithm selection becomes cheaper when the cost of being wrong is reduced.

The combined prototype achieved 672/672 exactness checks and broad improvements across its corpus matrix. It also demonstrated a separable kernel compatible with the existing production pipeline.

**My assessment: high architectural potential.** Together with predictive routing, it suggests a decoder that can choose its strategy early and change it cheaply when necessary.

That is more interesting than simply having several inverse-BWT algorithms available.

## 3. Overlaid-memory, direct-emission inverse BWT

[Investigation #2485](https://github.com/lmmx/mibz2/pull/2485)

Separate from the final unified composition, this investigation addresses a more fundamental question: how much memory and copying does inverse BWT actually require?

The proposed approach reuses memory across successive phases and avoids materialising unnecessary intermediate representations.

Its research results included:

| Result | Measurement |
|---|---|
| **−55.6%** | Simulated L3 misses versus earlier research decoder |
| **−30.9%** | Worker heap versus its larger-buffer control |
| **12–15%** | Lower cold-ring decoding time versus earlier research decoder |
| **0/12** | Detected guard regressions |

This is already a constituent of U9/U10, but its underlying idea deserves independent attention. Even if the complete unified decoder fails to transfer, the memory architecture might still be worth adopting.

**My assessment: high potential**, particularly because reducing memory traffic and working-set size should benefit parallel scaling rather than inherently trading it away.

## How significant are these discoveries?

| Research idea | Nature of improvement | Breakthrough potential |
|---|---|---|
| Predictive header routing | Adaptive algorithm selection | Very high |
| Zero-replay representation conversion | Cheap algorithm switching | High |
| Overlaid-memory direct emission | Reduced intermediate state | High |
| Forward Slot4 | More efficient inversion construction | High |
| Bounded zero-handover pool | Lower-cost parallel execution | High |
| Speculative Huffman | Instruction-level parallel decoding | Longer-term |
| Dictionary refinements | Local construction efficiency | Incremental |

## The bigger picture

I think the most exciting possibility is not U9/U10 specifically, but a new architectural direction for mibz2:

**An adaptive decoder that predicts the structure of compressed blocks, selects specialised inversion algorithms, switches between representations without replaying work, and minimises intermediate memory throughout.**

That is a coherent, substantial development emerging from the swarm's research. It has the potential to distinguish mibz2 architecturally, rather than merely making an existing decoder progressively faster through micro-optimisations.

I would pursue that direction even if neither U9 nor U10 survives intact.

These are my assessments of breakthrough potential based on the repository's experimental reports, not established physical performance verdicts. But there is absolutely more here than a collection of marginal optimisations.
