I think there's something genuinely exciting emerging from the swarm's work. And it's bigger than just making individual parts of bzip2 decompression faster.

The agents are gradually discovering how to build a **more intelligent, adaptive decoder**.

There are three particularly important discoveries.

## 1. The decoder can anticipate what kind of work it needs to do

Normally, mibz2 has to decode some of the data before it knows which inversion algorithm is appropriate.

The agents discovered that the compressed block's header already contains enough information to make a remarkably good prediction.

```mermaid
flowchart TD
    A[Read compressed block header] --> B[Predict the block's structure]
    B --> C["Open decoder<br/>Suitable structured data"]
    B --> D["Alternative decoder<br/>Ordinary prose, code and other data"]
```

This prediction takes very little computational effort, yet it could save a substantial amount of unnecessary work.

It was tested across 13 different corpora, including Wikidata, prose, source code and synthetic data.

The resulting combined experimental decoder achieved roughly **27–29% less decoding time on Wikidata and 18% less on parallel text decoding**, without detected valid regressions across its test matrix.

That's a potentially big idea because it benefits different kinds of data, rather than sacrificing one for another.

## 2. The decoder can change its mind without starting again

Even if the prediction is occasionally wrong, the agents have discovered another mechanism that could make that inexpensive.

Imagine the decoder starts using Open, but halfway through discovers that a different inversion algorithm would be more suitable.

Instead of throwing away the work, it can transform the intermediate representation into the one required by the alternative algorithm.

```mermaid
flowchart TD
    A[Start with Open] --> B[Discover a better decoding strategy]
    B --> C["Convert existing work in place<br/>No replay. No additional heap allocation."]
    C --> D[Continue decoding]
```

This was demonstrated with 672 successful exactness checks.

The combination of these first two discoveries is particularly powerful. You can make an educated prediction early, knowing that changing course need not be prohibitively expensive.

## 3. The decoder can do much more with much less memory

The agents have also been reconsidering how intermediate data is represented, stored and moved around during inverse BWT.

Instead of creating separate buffers for each stage, they have found ways to reuse the same memory, eliminate copying and avoid unnecessarily zeroing large allocations.

| | |
|---|---|
| **55.6%** | Fewer simulated L3 cache misses |
| **30.9%** | Less worker heap memory |

These improvements were measured against earlier research implementations. They matter particularly because memory traffic and cache contention are major obstacles to efficient parallel decompression.

Making each worker cheaper could help the entire decoder scale better.

## What happens when we combine these ideas?

That's essentially what the experimental U9/U10 decoder represents.

It's an early attempt to bring these discoveries together into one functioning architecture.

Its cloud research results are very encouraging:

| Data | Throughput improvement |
|---|---:|
| Wikidata | Up to 43% |
| Parallel text | 10–20% |
| Random data | Faster |
| Repeating patterns | 6–7× |
| Single repeated byte | 1.4–1.7× |

It also substantially reduced peak memory consumption.

**Wikidata peak memory — experimental comparison**

| | Peak memory |
|---|---:|
| Existing decoder | **89.5 MiB** |
| New combined decoder | **58.4 MiB** |

**Approximately 35% less memory**

These are not yet physically validated results, and there are some implementation defects to resolve. But even if this particular combined implementation doesn't work out, the underlying discoveries remain valuable.

## What I find most exciting

I wouldn't think of today's research as merely discovering a handful of optimisations.

The swarm is beginning to establish the foundations for a decoder that:

- Anticipates the structure of compressed data.
- Chooses the best algorithm for that structure.
- Changes strategy without wasting previous work.
- Minimises the memory and copying needed throughout.

That's a coherent architectural vision, not just a collection of benchmark improvements.

And importantly, it emerged through several independent agents discovering different mechanisms and subsequently combining one another's work.

**There is genuine potential for a breakthrough here.** The remaining question is how much of that potential survives real hardware testing and production integration.

I think you have good reason to be excited about today's research, without needing to resolve that question tonight.
