# Two more of Dot's ideas, against the records

6 December 2026, 21:39. The owner relayed two further proposals from Dot. The owner's message and Claude's response are preserved verbatim.

## Owner prompt (21:39)

Two more I’d actually put on the table:

**1. Use short-word counts to order pieces, not just exact overlaps.** Make a graph whose edges are the block’s short words and whose vertices are their overlapping prefixes and suffixes. Where there’s only one way out, spell the entire corridor in one go. Where there’s a choice, ask for just enough evidence to decide it. The difference from the unique-overlap idea is that this can use *repeated* contexts. The trap, which our census exposed: “this context forces the next byte” does not mean “I know which occurrence comes next.” So I’d give the assembler the counts for free and see how much it can actually place in order before it needs help. If it needs a row address at nearly every join, kill it.

**2. Try to break the scanner’s dependence, not the walk’s.** Huffman decoding is serial because you need to know where one code ends to start the next. What if a short bit window could be decoded from several plausible incoming states, and most of those interpretations quickly *merge*, yielding the same suffix of symbols? That would let workers discover useful work ahead of the scanner. The catch is that bzip2 switches Huffman tables after groups of symbols: agreeing on a bit boundary alone isn’t enough. The first test is a census on real blocks: how often do candidates agree on the **full state**, how far in, and how much duplicate work did they spend getting there? I’d search the old resynchronisation work before building anything.

I’d put my time into **the scanner idea** of these two. Not because speculative decoding is new, but because it attacks a bottleneck that would still be there even if the word-algebra work gave us a free traversal.

## Claude response

Both have been tried, and the records say a good deal about each.

**2, speculative Huffman decoding, is a scoped STOP from 27 November.** The census Dot asks for exists: docs/journal/2026-11-27-explore/huffman-self-sync.md. It ran on all 431 blocks.
- **Bit synchronisation:** after a median of 3 codewords, wrong bit positions merge with the right one.
- **Full state:** the group index, which picks the table, doesn't converge. From 801 index hypotheses, about 131 distinct states were still alive after 16 kbit, and none of 699 chunk starts collapsed to a single state.
- **Cost:** carrying the hypotheses costs about 30× the whole block's serial scan, to save at most a block's scan divided by k.
- **And it's dominated anyway.** The 10 November magic-candidate scan already parallelises scanning across blocks with no redundant decoding, because a block's start state is known exactly at its magic. On the i9 it was *not* faster on Wikidata at level 9. The reason matters most: it moves scan CPU onto the workers, and the workers are also near binding.

What's left open there is narrow: any scheme that learns the group index exactly by other means. bzip2 stores nothing that gives it.

The general lesson: with both stations close to binding, *moving* work between them doesn't reach 10 GB/s. Only removing it does.

**1, assembly from short-word counts, is half-tested in assembly.md §4.** That section counts, for each context order, the Open starts in the once-used region whose whole span to the next start is forced, meaning the next byte has only one continuation at that order. At order 8 there are 6.08M such adjacent starts, against 8.49M visits in the region. So with counts given for free, the corridors' bytes are largely determined at high order. But two costs stand against it:
- **Order.** Dot's own trap applies: a forced byte isn't a known occurrence. The order of the corridors relative to one another is still the last-exit tree and exit-ordering data, and ChatGPT showed that a single forced step can still hide any of C(2m, m) possible destination orderings.
- **Acquisition.** Enumerating order-8 contexts from the runs took 77.2M interval intersections on the same blocks.

The missing measurement is exactly Dot's: with the counts free, at how many joins does the assembler still need a row address? That can be computed from the assembly checkers' dumped columns. I'll add it to the fragment-ordering lead as its kill test.

**My read.** The prior-attempt rule caught both ideas within minutes, which is the rule working. But it also says something less comfortable. Every route we've named tonight either was tried in November or runs into the same pair of facts:
- the residual is largely random;
- both stations are near binding, so relocating work doesn't help.

I'd now wait for the Pro answer rather than generate more candidates by hand. If it finds nothing that survives these two facts, the honest next step is to prove the floor on Wikidata and move the mathematical effort to the corpora where it doesn't hold.

## Correction (21:40)

The closing "read" repeats the overreach corrected in [why-word-combinatorics-returned-to-rauzy-veech.md](why-word-combinatorics-returned-to-rauzy-veech.md). "The residual is largely random" constrains run-based and orbit-following methods. It is not a bound on the decoder. Dot's refined free-fragment test, which uses the shortest unique overlap at each join, is recorded in the synthesis programme's fragment-ordering lead.
