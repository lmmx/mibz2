---
title: "A program's performance, described by a smaller program"
image: assets/social/blog-2026-12-17-performance-described-by-a-program.png
description: "Seven papers over twenty-two years moved from limits on a block of code to a program that returns its cost, and show what mibz2's performance model should borrow."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# A program's performance, described by a smaller program

Seven papers over twenty-two years moved from limits on a block of code to a program that returns its cost, and show what mibz2's performance model should borrow.
{: .post-dek }

17 December 2026 · 14 min read · [Research synthesis](#9-what-should-we-build)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

Programmers have long been able to write down what a function returns and have a machine check it. Writing down what it costs has been harder. The seven papers reviewed here, published over twenty-two years, each propose a way to do it, and read in order they show the description itself changing. It begins as a limit attached to a block of code. It becomes a comparison between two methods, then a probability distribution. In the most recent work it is a program in its own right, which takes the same input as the original and returns the cost instead of the answer.

Two groups reached that last form from opposite directions. Systems researchers at EPFL got there by trying to explain network code to the people who operate it. Type theorists around Carnegie Mellon got there because, once a program can toss coins or read mutable state, no single number can state its cost.

The reading was done for mibz2, a bzip2 decoder whose speed depends on how its tables sit in cache and on how many memory loads are in flight at once. The project has [proposed](https://github.com/lmmx/mibz2/blob/315edc5dbc2701a12387aa9b6e15bb5144dd04c2/docs/journal/2026-12-17-performance-model-proposal.md) writing down what it has learned about those facts as a *performance model*, a set of relations between the quantities that describe a block, the memory they occupy and the machine, which could then be tested against the project's history of releases and rejected ideas. That is a proposal, not a result. These papers supply most of the parts such a model needs, and together they show which part is missing.

Four conclusions come out of the reading, and the sections below show how each is known. The form to copy is a small program that takes a block's measured structure and returns the memory accesses that [Open](2026-11-19-open-returns.md), the decoder's main kernel, would make ([section 9](#9-what-should-we-build)). Counting cache misses is not enough for us, because the two tools closest to our need do not model loads that overlap, and overlapping loads are how the decoder hides its misses ([sections 4 and 5](#4-what-if-the-interface-were-a-program-pix-2022)). Cost theory already has a place for overlap: the type-theoretic work counts parallel cost as a pair, the total work and the longest chain of dependent steps, and loads can be counted the same way ([section 6](#6-how-can-cost-and-correctness-share-one-proof-calf-2022)). Finally, several of our habits have known failure modes, described in sections 2 and 3. We read one corpus, trust a processor that runs in two clock modes, and compare each release only with its predecessor.

<aside class="il-gloss" markdown>**Open, retained rows and thick strips.** Herein are three terms the post leans on. bzip2 stores a block of text as the last column of its sorted rotations, the Burrows–Wheeler transform, and decoding walks that table one dependent memory read at a time. **[Open](2026-11-19-open-returns.md)** is the kernel that decodes by walking only about a tenth of the rows. Those it keeps are its *retained rows*, and the *thick strips* are the long stretches of consecutive rows it removes. A model of the walk therefore starts from three counts of a block, and the decoder's speed follows from them.</aside>

## 1. What did the first performance assertions look like? (Vetter and Worley, 2002)

Performance assertions predate this paper. Perl and Weihl's PSpec, described in [Performance Assertion Checking](https://doi.org/10.1145/168619.168630) (1993), had developers write assertions over a log of timestamped events, which a separate checker then read. Vetter and Worley, in [Asserting Performance Expectations](https://doi.org/10.1109/SC.2002.10046), moved the assertion into the program. A programmer marks a region with `pa_start` and `pa_end` and states what is expected of it. The expression can use hardware performance counters and any value that the program chooses to pass in. A runtime library picks the instrumentation that the expression needs and evaluates it while the program runs.

Checking during the run changes what an assertion is for. A program that evaluates its own expectations can react to the outcome, and a measurement that meets its expectation need not be stored, which would matter on a large machine where the raw data is unmanageable (the second point is our inference, not one the sources state). The abstract, as we could read it, describes a methodology and prototype for stating performance expectations explicitly in source code, in place of reading raw data against expectations that stay in the analyst's head.

The limits are in the form of the claim. Rogora's thesis, which reviews this work, observes of PSpec and of Vetter and Worley together that both let developers specify fixed bounds on a metric such as running time, offer no statistical approach based on the distribution of that metric, and need the assertions to be specified by hand. A paper on [performance assertions for mobile devices](https://www.raimondas.com/PerformanceAssertions.camera.4.pdf) adds that Vetter and Worley "only presented the idea of online assertions", leaving the problems of applying it to large systems unexamined.

*We could not obtain the full text of Vetter and Worley, so this section rests on the abstract and on the descriptions in these two later works, listed under Sources.*

## 2. Why state a comparison instead of a limit? (Stochastic Performance Logic, 2012)

A limit in milliseconds is wrong on the next machine. Bulej and colleagues in Prague, in [Capturing Performance Assumptions using Stochastic Performance Logic](https://doi.org/10.1145/2188286.2188345), replace it with a comparison. Their logic, SPL, treats a method's running time on a given workload as a random variable. Its claims read like this one, from the paper: "On buffers of 256, 1024, 4096, 16384, and 65536 bytes, the Rijndael encryption algorithm is at least 10% faster than the Blowfish encryption algorithm and at most 200 times slower than array copy." In Java the claim is an annotation on the method, so it also documents it.

Each comparison is decided by a statistical test (a one-sided [Welch's *t*-test](https://en.wikipedia.org/wiki/Welch%27s_t-test){ .il-ref }) on collected timings. Measuring is expensive, so a SAT solver, a program that finds assignments satisfying a logical formula, works out which of the comparisons the truth of the whole formula depends on, and only those are measured. Their own example shows the method at work. The claim about copying an array failed at a factor of 200, where the test rejected it for three of the five buffer sizes, and held at 275. The authors also note that a result of "true" is weak when it only means that the tests failed to reject the claim, so they give a stricter form of each relation in which "true" means every test rejected the opposite.

Two of the stated limits apply to us directly.

The first is that the relation is not transitive. The paper says the analogue of transitivity "cannot be introduced" because it does not hold for every interpretation, and it is deliberately absent. If each version tests as no slower than the one before, the last may still be slower than the first. Our archive holds forty-five releases, each timed on the same Wikidata file against its predecessor, and at ten threads twenty-seven of them show no clear change. Because each was compared only with the one before, that run of results does not show that nothing drifted.

The second is that the test assumes one peak and light tails. The authors say their approach suits methods whose performance "can be reasonably described by a mean value, i.e. the underlying distribution is unimodal, without heavy tails", and that the mean describes a multi-modal distribution poorly. The i9 workstation on which our releases are timed has shown [two clock modes](2026-11-28-clock-modes-and-memory-noise.md), with every thread about 1.45 times slower in the slow one, whenever runs followed each other too quickly.

<aside class="il-gloss" markdown>**The i9's clock modes.** The project's reference machine is a ten-core Intel Core i9-10900K desktop processor. When one timed run began within a fraction of a second of the last, the chip could be caught part-way through a change of boost state and stay below its full clock for the whole run, so the same code produced two clusters of timings. A pause of two seconds between runs removes the effect ([the post on it](2026-11-28-clock-modes-and-memory-noise.md)), and a statistic that averages the two clusters describes neither.</aside>

## 3. Can the distribution be learned from runs? (Freud, 2020)

Rogora and colleagues, in [Analyzing System Performance with Probabilistic Performance Annotations](https://doi.org/10.1145/3342195.3387554), keep the random variable and stop asking the programmer to supply it. Their annotation language is meant to be generated automatically, "possibly without any manual input from the performance analyst". Freud instruments a C or C++ binary, records a method's cost beside the values of variables in the program, and fits an annotation. For `std::list<int>::sort` it finds, with the time in microseconds and *s* the list's length:

```text
time ~ Norm(0.15 * s * log(s), 72124.40)
```

The time is normally distributed, with a mean that grows as *s* log *s*. The useful part is the vocabulary: the cost is expressed in the program's own terms. Costs can be running time, lock waiting or holding, memory, or minor and major page faults.

Annotations can also have *scopes*, conditions that split the input range. The same sort, run with its resident memory limited to 36 MB, gets three. Small lists follow *s* log *s*, a middle range climbs steeply as the list overflows memory, and long lists are linear again, at a lower slope. When no variable explains the cost, Freud describes it as a mixture instead, giving each behaviour a probability, so a method with two behaviours is described as having two.

The results on real software are specific. In MySQL, one form of a query grew quadratically while an equivalent form grew linearly. Freud traced the difference to a function called `key_or()`: each call costs time that grows with the size of a key, and it is called again and again as that key grows. The bug report had been marked fixed in MySQL 8, and Freud showed it was still present in 8.0.15. The cost of instrumentation was at most 21% with only the instrumentation needed, and 31% when more was instrumented than the annotations required.

Freud's authors are clear about the weakness of learning from observation: an annotation cannot contain a variable that never varied. The thesis gives the example that, had no experiment used different list sizes, the size would not appear in the sort's annotation, and a behaviour never observed cannot be predicted. Our release series uses one Wikidata file, so no model fitted to it can say anything about how cost depends on the data. Annotations can refer to one another, so that a function's annotation includes those of the sorts it calls, but predicting the cost of a method that was never observed is described as a direction for future work.

*The Freud details here come from Rogora's doctoral thesis of the same title. The conference paper itself could not be fetched from this environment.*

## 4. What if the interface were a program? (PIX, 2022)

[Iyer, Argyraki and Candea](https://www.usenix.org/conference/nsdi22/presentation/iyer) start from documentation. Anyone can use a library they did not write because its interface says what it does in far less space than the code. Nothing comparable says how it performs. They propose a *performance interface*: a short Python program that takes the same input as the original and returns what processing it will cost, in latency rather than throughput. Their tool, [PIX](https://github.com/dslab-epfl/pix), extracts one from the code of a network function, such as a firewall or load balancer, using symbolic execution to enumerate the paths through it.

<aside class="il-gloss" markdown>**Symbolic execution** runs a program on placeholders in place of real inputs and records, for each path through the code, the condition on the input that selects it. Wherein a test exercises one input, this exercises every path, which is why PIX and the tool in the next section can speak of all inputs and not only those a benchmark happened to try. It is also why loops with no fixed bound trouble them.</aside>

Two ideas in PIX transfer to mibz2 without the tool.

**Performance-critical variables** stand for everything beyond the input that affects cost, such as how full a hash table is. The paper took the idea from earlier work on performance contracts. The interface's costs are formulas in these variables. Open has its own: the rows it retains, the thick strips it eliminates, and the distinct bytes in the block. The proposal reached the same idea under the name *quantities*.

**Resolution** is the smallest difference that an interface distinguishes. A path that costs 12 instructions more than its neighbour is merged with it if the reader asked for a resolution of 20, and the interface gets shorter. This is the honest way to handle an effect we have already measured: branch alignment alone moved unchanged code by [8.5%](https://github.com/lmmx/mibz2/blob/315edc5dbc2701a12387aa9b6e15bb5144dd04c2/frontier/deltas/2026-12-17-deferred-tour-writer-cost.md). A model of mibz2 should declare a resolution coarser than that and refuse to rank anything finer.

<aside class="il-gloss" markdown>**Branch alignment.** The position of a conditional jump in the executable, relative to 32-byte boundaries, can change how fast the processor runs it, whatever the jump computes. In the experiment cited, a build that kept every conditional jump from crossing a 32-byte boundary made the unchanged baseline 8.5% faster, because two jumps on its hot path had crossed such boundaries, and that reversed two rewrites that had looked like gains.</aside>

PIX was tested on twelve open-source network functions, several of them in production. Its interfaces had 26 to 210 times fewer lines than the code. Predicting the median latency, the largest error across the twelve was 1.8% in instructions and 4% in memory accesses, at the finest resolution, where PIX does worst, and it vanished at any reasonable resolution. Cycles were harder, with errors up to 26%, and for the slowest 1% of packets the error reached 61%. The authors attribute the second figure to a hardware model too simple for the tail of the distribution. Comparing the interfaces of successive versions of Facebook's Katran load balancer exposed a 14.6% rise, over three years, in the maximum number of instructions predicted for a new flow, counted in LLVM instructions.

The formula that turns counts into cycles explains why we cannot adopt it as it is. PIX adds the instructions, at a base cycles-per-instruction rate, to the last-level cache misses, each charged a measured miss latency. The authors note that measuring that latency properly would mean accounting for instruction- and memory-level parallelism, and avoid it by restricting themselves to functions whose state sits in a few pre-analysed data structures, each priced by a microbenchmark. That is sound when misses happen one at a time. Open's walk deliberately has several outstanding at once, so a count of misses times a latency would overprice it.

## 5. Can the memory accesses be a program too? (CFAR, 2024)

The same group's next paper, [CFAR](https://www.usenix.org/conference/osdi24/presentation/iyer), is the closest work we found to what mibz2 needs. It separates two questions that profilers mix: what memory the code touches, and what that means for a particular cache.

The first answer is a *distillate*: a Python program, generated from the code, that takes the same input and returns the sequence of memory accesses the code would make. The second comes from a *projector*, a short program that asks one question of any distillate. One reports how the cache footprint grows with the input. Another replays the accesses through a cache model and reports hits and misses. A third checks whether a secret ever influences an address, which would leak it. The first and third are each under 100 lines, and the second about 800, almost 600 of which translate a cache model from the gem5 simulator. None knows anything about the code being studied.

The predictions are testable, and the paper tests them. It first counted the cache lines that a packet on the fast path of each TCP stack touches: twelve for Linux 6.5, eight for Linux 6.8, five for the stack used by the IX kernel-bypass operating system and four for lwIP, though Linux's connection structure occupies forty-two lines in all. From those counts it predicted how many connections each stack could hold before its working set overflowed the last-level cache and latency climbed.

| TCP stack | Predicted | Observed |
|---|--:|--:|
| Linux 6.5 | 28,000 | 26,000 |
| Linux 6.8 | 47,000 | 44,000 |
| IX (bypasses the kernel) | 76,000 | 72,000 |
| lwIP | 91,000 | 86,000 |

It also led to changes. In IX, a single field on a connection's fifth cache line was being updated on the fast path, to record that the connection was still live. Moving it into the first four lines let the stack hold 88,000 connections, up from 72,000, before misses slowed it. In a research kernel, a memory-mapping call with invalid permissions touched 201 cache lines before failing, because it checked permissions only after walking and preparing the page tables, and 3 once the check was moved earlier.

This is the argument the proposal makes for Open, carried out on other code: a structural fact sets a footprint, the footprint meets a cache size, and the meeting point can be predicted and then measured.

CFAR's limits are the decoder's main features. Loops without a statically computable bound suit it badly, arbitrary symbolic pointers can overwhelm it, and multi-threaded code is not a good fit. Open's walk is an unbounded loop whose every address comes from the last load, run on ten cores. The tool also reports hits and misses and not time, and the authors say it cannot reason about speculative memory accesses, since the scheduling of an out-of-order processor is not public. We found no treatment of overlapping loads in what we read. The one discrepancy the authors report between prediction and measurement, in a hash table's deletions, they put down to a hardware prefetcher that their cache model does not include.

## 6. How can cost and correctness share one proof? (calf, 2022)

The other line of work starts from a difficulty in logic. Insertion sort and merge sort are the same function: they return equal results for every input. In a mathematical theory of programs, equal things cannot be told apart, so no function inside the theory can say that one is faster.

calf, introduced by Niu, Sterling, Grodin and Harper in [A Cost-Aware Logical Framework](https://doi.org/10.1145/3498670), resolves this by making cost an effect. A program is annotated with `step`, which charges some number of units and otherwise does nothing. The theory then has two views of it. In one, the steps count, and the two sorts differ. In the other, called the *extensional phase*, every step is erased, and they are equal. A theorem of the system, *noninterference*, guarantees that the cost annotations can never affect the result. The whole development is checked in the [Agda](https://en.wikipedia.org/wiki/Agda_(programming_language)){ .il-ref } proof assistant.

This is the arrangement that the [proof programme](https://github.com/lmmx/mibz2/blob/315edc5dbc2701a12387aa9b6e15bb5144dd04c2/docs/team/research-charter/PROOF-PROGRAMME.md#59-cost-theorems-beside-correctness-theorems) asks for when it wants a cost theorem beside each correctness theorem: one program, two statements about it, and a guarantee that the bookkeeping for the second cannot disturb the first.

What a step stands for is the author's choice. The paper counts the arithmetic `mod` operations in [Euclid's algorithm](https://en.wikipedia.org/wiki/Euclidean_algorithm){ .il-ref }, the list iterations in a batched queue and the comparisons in a sort. Nothing prevents it from counting loads from memory.

More useful still is its treatment of parallelism. There the cost is a pair: the *work*, which is the total, and the *span*, which is the longest chain of steps that must happen in order. Running two computations side by side adds their works and takes the larger of their spans, and the paper derives tight bounds for both the sequential and the parallel cost of merge sort. **Counting loads this way describes memory-level parallelism.** For Open's walk the work is about one load for each retained row, whatever the number of lanes, the independent chains of the walk that the processor can advance together ([four lanes](2026-11-28-four-lanes-forward.md)). With four lanes of roughly equal length, the span is about a quarter of that. The application to loads is ours and not the paper's, and it leaves out one thing the hardware imposes, a ceiling on how many misses can be outstanding.

## 7. When is a bound another program? (decalf, 2024)

calf states a bound as a number, and its successor shows where that fails. In [Decalf: A Directed, Effectful Cost-Aware Logical Framework](https://doi.org/10.1145/3632852), Grodin, Niu, Sterling and Harper admit programs with effects beyond cost, of which the paper works through probabilistic choice. Take randomised quicksort. Its number of comparisons differs on every run, so there is no single cost recurrence to state, and the paper's own reading is that the cost is random by design.

Their answer is that a cost bound should be another program. decalf gives every type an ordering, in which one program is bounded by another when their behaviour agrees and the first costs no more than the second. Quicksort is bounded by a program that charges |*l*|² steps and returns the sorted list. In a second example, a list is mapped with a function whose cost is a coin flip: with some probability it costs a fixed amount, and otherwise nothing. The bound for the whole mapping is a program that draws from a binomial distribution, one trial for each element.

Ordinary bounds are the special case in which the bounding program charges a fixed number of steps and returns the answer: insertion sort by |*l*|², merge sort by |*l*| lg |*l*|. And since a bound agrees with its program on the result, proving the two bounds also proves that the two sorts are the same function.

Every program bounds itself, exactly and uselessly: a program costs what it costs. A good bound is a simpler program that is still above the original, and finding one means choosing which details to drop. That is the choice PIX makes with its resolution, made there by a number and here by a proof.

The paper is candid about the other side. If nothing is known about a function passed in, the only reasonable bound for mapping it is the mapping itself, and a concise bound exists only when some property of the input is known. Its worked examples are sorting, randomised quicksort and list mapping. Shared mutable state and parallel composition do not appear in them, so applying the framework to a walk that has both would be new work and not a lookup.

## 8. How do the seven compare?

| Work | What describes the cost | Who writes it | What it is checked against |
|---|---|---|---|
| Vetter and Worley, 2002 | A limit on counters and timings | The programmer | Each run |
| SPL, 2012 | A comparison between methods | The programmer | A statistical test |
| Freud, 2020 | A distribution over program variables | Learned from runs | More runs |
| PIX, 2022 | A program returning cost | Extracted from source | Measured counts and cycles |
| CFAR, 2024 | A program returning memory accesses | Extracted from source | Replayed runs, and latency |
| calf, 2022 | A number, proved | The programmer | A proof checker |
| decalf, 2024 | A program, proved to be a bound | The programmer | A proof checker |

The proofs are exact about a cost model that someone chose, and say nothing about whether it fits a processor. The systems tools are tied to a processor, and give no guarantee beyond the paths they explored. A model of mibz2 needs both halves: relations proved about the permutation, and prices measured on the machine.

## 9. What should we build?

**Write the distillate by hand.** CFAR's tool would probably fail on Open, but its output format would not. A program that takes the retained rows, strips and lanes, and returns the accesses, can be written from the existing proofs. For the walk alone it is short:

```python
def open_walk(m, lanes):
    """The walk over m retained rows. An illustration, not a finished model."""
    return {
        "table_bytes": 4 * m,  # one 32-bit link a row
        "loads": m,  # the work: every row is visited once
        "chain": m / lanes,  # the span: loads that must wait in turn
    }
```

Running it beside an instrumented walk on real blocks would test it, as CFAR tests its distillates by replaying the binary.

**Give it both numbers.** The work fixes the traffic and the span fixes the waiting. The proposal's worked example needs both to be explained: cutting the retained rows by three quarters brought the edge table from about 456 KB to 110 KB and made the walk only 16.5% faster. A model that multiplied misses by latency would have promised far more.

**State its resolution,** and refuse to rank changes smaller than the alignment effect.

**Vary what we want to learn about.** More corpora and block sizes are needed before any model fitted here can speak about data.

**Compare releases with more than their neighbours.** An occasional direct run against a much older release would catch slow drift that a chain of single steps cannot rule out.

Two parts of the proposal have no counterpart in these papers. None of them records the alternatives that were rejected, or why, and none asks whether a model could have judged a project's past decisions before they were made. With 174 recorded [dead ends](https://github.com/lmmx/mibz2/blob/315edc5dbc2701a12387aa9b6e15bb5144dd04c2/frontier/dead-ends.tsv) beside forty-five measured releases, mibz2 is unusually well placed to try.

---

**Sources:**

- J. S. Vetter and P. H. Worley, "Asserting Performance Expectations", SC 2002, [doi:10.1109/SC.2002.10046](https://doi.org/10.1109/SC.2002.10046). Read as [the abstract](https://impact.ornl.gov/en/publications/asserting-performance-expectations/) and through the accounts in Rogora's thesis (below) and in [a later paper on mobile devices](https://www.raimondas.com/PerformanceAssertions.camera.4.pdf) (R. Lencevicius and E. Metz, ISSTA 2006).
- S. E. Perl and W. E. Weihl, "Performance Assertion Checking", SOSP 1993, [doi:10.1145/168619.168630](https://doi.org/10.1145/168619.168630).
- L. Bulej, T. Bureš, J. Keznikl, A. Koubková, A. Podzimek and P. Tůma, "Capturing Performance Assumptions using Stochastic Performance Logic", ICPE 2012, [doi:10.1145/2188286.2188345](https://doi.org/10.1145/2188286.2188345), [PDF](https://research.spec.org/icpe_proceedings/2012/p311.pdf).
- D. Rogora, A. Carzaniga, A. Diwan, M. Hauswirth and R. Soulé, "Analyzing System Performance with Probabilistic Performance Annotations", EuroSys 2020, [doi:10.1145/3342195.3387554](https://doi.org/10.1145/3342195.3387554). The details here come from Rogora's [doctoral thesis](https://folia.unifr.ch/documents/319226/files/2020INFO024.pdf) of the same title.
- R. Iyer, K. Argyraki and G. Candea, "Performance Interfaces for Network Functions", NSDI 2022, [PDF](https://dslab.epfl.ch/pubs/pix.pdf).
- R. Iyer, K. Argyraki and G. Candea, "Automatically Reasoning About How Systems Code Uses the CPU Cache", OSDI 2024, [PDF](https://usenix.org/system/files/osdi24-iyer.pdf).
- Y. Niu, J. Sterling, H. Grodin and R. Harper, "A Cost-Aware Logical Framework", POPL 2022, [doi:10.1145/3498670](https://doi.org/10.1145/3498670), [arXiv:2107.04663](https://arxiv.org/abs/2107.04663).
- H. Grodin, Y. Niu, J. Sterling and R. Harper, "Decalf: A Directed, Effectful Cost-Aware Logical Framework", POPL 2024, [doi:10.1145/3632852](https://doi.org/10.1145/3632852), [arXiv:2307.05938](https://arxiv.org/abs/2307.05938).
- mibz2's own figures are from [the performance model proposal](https://github.com/lmmx/mibz2/blob/315edc5dbc2701a12387aa9b6e15bb5144dd04c2/docs/journal/2026-12-17-performance-model-proposal.md) and its [release table](https://github.com/lmmx/mibz2/blob/315edc5dbc2701a12387aa9b6e15bb5144dd04c2/docs/journal/2026-12-17-performance-model-proposal/releases.tsv). The reading notes are in [the research journal](https://github.com/lmmx/mibz2/blob/315edc5dbc2701a12387aa9b6e15bb5144dd04c2/docs/journal/2026-12-17-performance-described-by-a-program.md).

Every figure from the papers was checked against the PDFs listed above, apart from those of the Vetter and Worley paper and of the Freud conference paper, as noted in their sections.
