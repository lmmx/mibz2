# The response, verbatim

*Origin: Claude chat, 11:55am, Tuesday 29 December 2026. Filed unedited. Sources and later corrections are in
[README.md](README.md).*

---

You're missing less than you'd think. mibz2 already cites CFAR, calf, CEGIS, max-plus algebra and network calculus. The gaps I found are in how the pieces connect. I read upigz's master and its CP72 research branch, plus a selection of the mibz2 journals.

## 1. Calibrate the ordering, not the wall time

upigz's v5 model misses i9 wall times by 22–27% (median), so it abstains on close calls. But you mostly need to know which arm wins, and shared errors cancel in a ratio.

I re-scored its abstentions on the valid i9 W6 comparisons:

- **Hit rate:** its discarded guess was right on 122 of 144 (85%). Always picking the more frequent winner gets 74.
- **Transfer:** I fitted one shrink factor (0.73) and one noise term on your VM data only. On the i9 that gave a Brier score of 0.160, where a coin flip scores 0.25.

This is after the fact, and the cells are correlated across just seven corpora. Preregister it before trusting it.

mibz2's planner already works this way. It prices changes against a measured parent, and reports 0.1–0.3 point accuracy when every touched stage is priced.

The theory to read:

- **Ordinal optimisation (Ho):** noisy measurements reveal the right order exponentially faster than they pin down the values.
- **Model discrepancy (Kennedy and O'Hagan; Brynjarsdóttir and O'Hagan):** leaving out a term for the model's own wrongness makes fitted parameters biased and overconfident. That may be why your fitted prices don't transfer.
- **Multi-information source optimisation (Poloczek, Wang, Frazier):** it optimises an expensive target with help from cheap, biased, noisy proxies. Yours are Cachegrind, the VM and the i9. It would choose the next i9 run by expected value of information, and I found no trace of that idea in either repo.

## 2. Write the algorithm once and interpret it many ways

This is probably your "re-expressing things" problem. The decoder exists as fast Rust, a Rust distillate, a Lean model and a Python price model, all kept in step by hand.

The Lean link is also weaker than it looks. `lz77Cost` is a separate recursion sitting beside `resolveLZ77`, so the noninterference theorem is true by `rfl`. Nothing proves those costs belong to the steps the decoder executes.

The fix is **tagless final** style: write the kernel against an abstract set of operations, then swap the interpreter to get fast code, counts or a memory trace. In Lean, make cost an effect of running the program. decalf is the theory here, and in it a cost bound is itself just another program, which is close to a formal definition of a performance interface.

You set Aeneas aside for mibz2 because its hot paths are unsafe Rust. Your W6 candidate forbids `unsafe`, so it's worth another look for upigz's scalar kernels.

## 3. Derive the design space before searching it

This one is my own synthesis. A chunk with unknown history is a function from a 32 KiB window to bytes. Your designs are different ways of storing that function until its argument arrives:

| Design | What is stored |
|---|---|
| M1, re-decode | the unevaluated program (compressed bits) |
| M3a, tokens | partly evaluated syntax |
| M0, markers | the output with holes |
| M2, sparse patches | the output plus a list of holes |
| M3c, jump-Φ | the composed index map |

That is **defunctionalisation plus partial evaluation**. The axis is how far you evaluate before the window is known. Each point has a build cost, a size and an apply cost, so you could have listed these five up front and priced them on paper. The gaps between rows are your unexplored candidates, such as switching form per block.

For reading:

- Danvy and Nielsen, "Defunctionalization at Work".
- Morita et al., who derive divide-and-conquer programs automatically from pairs of sequential ones.
- Mytkowicz et al. on data-parallel state machines, which covers Huffman decoding.

## 4. Turn ideal parts into a stopping rule

This is the most direct answer on token cost. An NVIDIA paper gave optimisation agents a compact DSL plus "speed-of-light" bounds, which are close kin to your ideal parts. Stopping on the gap to the bound, or on stalled progress, saved 19–43% of tokens while keeping at least 95% of the speedup. That was replayed from logs, not run live.

For tighter bounds, see Orojenesis, which plots the least possible data movement against buffer size. It covers tensor algorithms, so you'd borrow the idea rather than the tool.

A second paper found that LLMs act as greedy local refiners, proposing near the current best. That matches mibz2's own note that the interface is "a filter, not a source of ideas". So let the algebra generate candidates and have agents fill them in.

## What theory won't fix

Your 128 KiB pointer chase took anywhere from 2.7 to 5.5 ms for identical work. No proof removes that. It's another reason to use paired comparisons, and to let one unstable cell void its own price rather than the whole calibration.

## Where I'd start

Start with section 1. It's cheap, uses data you already have, and tells you which i9 runs are worth queueing. Section 2 saves the most in the long run.

Which should we go into?

- **Calibration:** I draft the preregistration and scoring script for a "probability that A beats B" model.
- **Single source:** I sketch the operations trait and matching Lean cost semantics for one kernel, probably token replay.
- **Design space:** I work out build, size and apply costs for the table and look for unexplored points.
