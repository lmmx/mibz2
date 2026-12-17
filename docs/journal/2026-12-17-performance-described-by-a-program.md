# A program's performance can be described by a smaller program

*17 December 2026. A reading of seven papers, 2002 to 2024, for the
[performance model proposal](2026-12-17-performance-model-proposal.md).*
*Published as a post: [A program's performance, described by a smaller program](../site/blog/2026-12-17-performance-described-by-a-program.md).*

Programmers have long been able to write down what a function returns and have a machine check it.
Writing down what it costs has been harder. The seven papers here, published over 22 years, each
propose a way to do it, and read in order they show the description itself changing. It begins as a
limit attached to a block of code. It becomes a comparison between two methods, then a probability
distribution. In the most recent work it is a program in its own right, which takes the same input
as the original and returns the cost instead of the answer.

Two groups reached that last form from opposite directions. Systems researchers at EPFL got there by
trying to explain network code to the people who operate it. Type theorists around Carnegie
Mellon got there because, once a program can toss coins or read mutable state, no number can state its cost.

That matters to mibz2, a bzip2 decoder whose speed depends on how its tables sit in cache and how
many memory loads are in flight. The proposal asks for a written model of those facts. These papers
supply most of its parts, and together they show which part is missing.

**The takeaways:**

1. **The form to copy is a small program,** one that takes a block's measured structure and returns
   the memory accesses Open, our main kernel, would make.
2. **Counting cache misses is not enough for us.** The two tools closest to our need do not model
   loads that overlap, and overlapping loads are how the decoder hides its misses.
3. **Cost theory already has a place for overlap.** The type-theoretic work counts parallel cost as
   a pair, total work and longest chain, and loads can be counted the same way.
4. **Several of our habits have known failure modes,** described below: one corpus, two clock modes,
   and a long run of releases that each show "no clear change".

## 1. Expectations in the source: Vetter and Worley, 2002

Performance assertions predate this paper. Perl and Weihl's PSpec, described in
[Performance Assertion Checking](https://doi.org/10.1145/168619.168630) (1993), had developers write assertions over a log of timestamped events, which a separate checker
then read. Vetter and Worley, in
[Asserting Performance Expectations](https://doi.org/10.1109/SC.2002.10046), moved the assertion into
the program. A programmer marks a region with `pa_start` and `pa_end` and states what is expected of it.
The expression can use hardware performance counters and any value that the program chooses to pass
in. A runtime library picks the instrumentation that the expression needs and evaluates it while the
program runs.

Checking during the run changes what an assertion is for. A measurement that meets its expectation
can be thrown away, which matters on a large machine where the raw data is unmanageable. One that
fails can trigger a response. The authors show three uses: raising a performance exception,
validating a performance model, and letting an algorithm adapt itself from what it measures.

The second use is the one we want, and it is notable that it was there in 2002. The limits are in the
form of the claim. A later account points out that the assertions check fixed bounds, have no
statistical treatment of noisy measurements, and must all be written by hand.

*We could not obtain the full text. This section rests on the abstract and on descriptions in two
later works, listed under Sources.*

## 2. Comparisons instead of limits: Stochastic Performance Logic, 2012

A limit in milliseconds is wrong on the next machine. Bulej and colleagues in Prague, in
[Capturing Performance Assumptions using Stochastic Performance Logic](https://doi.org/10.1145/2188286.2188345),
replace it with a comparison. Their logic, SPL,
treats a method's running time on a given workload as a random variable and states claims such as
"over these buffer sizes, Rijndael is at least 10% faster than Blowfish, and at most 200 times slower
than copying the array". In Java the claim is an annotation on the method, so it also documents it.

Each comparison is decided by a statistical test (a one-sided Welch's *t*-test) on collected
timings. Measuring is expensive, so a SAT solver works out which comparisons the truth of the whole
formula depends on, and only those are measured. Their own example shows the method at work: the
claim about copying an array failed at a factor of 200 and held at 275.

Two of the stated limits apply to us directly.

- **The relation is not transitive.** If each version tests as no slower than the one before, the
  last may still be slower than the first. Our release table has 27 releases out of 45 with no clear
  change at 10 threads. Each was compared only with its predecessor, so that run of results does not
  show that nothing drifted.
- **The test assumes one peak and light tails.** It compares means, which describe a two-peaked
  distribution badly. The i9 has shown [two clock
  modes](../../frontier/DECODER.md), with every thread about 1.45 times slower in the slow one,
  whenever runs followed each other too quickly.

## 3. Distributions learned from runs: Freud, 2020

Rogora and colleagues, in
[Analyzing System Performance with Probabilistic Performance Annotations](https://doi.org/10.1145/3342195.3387554),
keep the random variable and stop asking the programmer to supply it. Their reasoning is that programmers predict performance
poorly, so it should be learned. Freud instruments a C or C++ binary, records a method's cost beside
the values of variables in the program, and fits an annotation. For `std::list<int>::sort` it finds:

```text
time ~ Norm(0.15 * s * log(s), 72124.40)
```

The time is normally distributed, with a mean that grows as *s* log *s* in the list's length. The
useful part is the vocabulary: the cost is expressed in the program's own terms. Costs can be running
time, lock waiting or holding, memory, or page faults.

Annotations can also have *scopes*, which split the input range. The same sort, run with limited
memory, gets three: small lists follow *s* log *s*, a middle range climbs steeply, and long lists
grow linearly again. When no variable explains the cost, Freud reports a weighted mixture instead, so
a method with two behaviours is described as having two.

The results on real software are specific. In MySQL, one form of query grew quadratically while an
equivalent form grew linearly, and Freud traced the difference to `key_or()`: each call costs time
linear in a key, and it is called again and again as that key grows. The bug had been marked fixed
and was still there. Instrumentation cost at most about 31%.

Freud's authors are clear about the weakness of learning from observation: **a variable that never
varied cannot appear in the annotation**. Our release series uses one Wikidata file, so no model
fitted to it can say anything about how cost depends on the data. A method's cost here also includes
everything it calls. Combining the annotations of several methods into a prediction for the whole is
described as a goal and left to future work.

## 4. An interface for performance: PIX, 2022

[Iyer, Argyraki and Candea](https://www.usenix.org/conference/nsdi22/presentation/iyer) start from
documentation. Anyone can use a library they did not write because its interface says what it does in
far less space than the code. Nothing comparable says how it performs. They propose a *performance
interface*: a short Python program that takes the same input as the original and returns what
processing it will cost. Their tool, PIX, extracts one from the source of a network function, such
as a firewall or load balancer, using symbolic execution to enumerate the paths through it.

Two ideas in PIX transfer to mibz2 without the tool.

**Performance-critical variables** stand for everything beyond the input that affects cost, such as
how full a hash table is. The interface's costs are formulas in them. Open has its own: the rows it
retains, the thick strips it eliminates, and the distinct bytes in the block. The proposal reached
the same idea under the name *quantities*.

**Resolution** is the smallest difference that an interface distinguishes. A path that costs 12
instructions more than its neighbour is merged with it if the reader asked for a resolution of 20,
and the interface gets shorter. This is the honest way to handle an effect we have already measured:
branch alignment alone moved unchanged code by
[8.5%](../../frontier/deltas/2026-12-17-deferred-tour-writer-cost.md). A model of mibz2 should
declare a resolution coarser than that and refuse to rank anything finer.

PIX was tested on 12 network functions, several of them in production. Its interfaces were 26 to 210
times shorter than the code, with a median error of at most about 4% on instruction and memory-access
counts. Cycles were harder, with errors up to 26%, and the slowest 1% of packets were harder still.
Comparing the interfaces of successive versions of Facebook's Katran load balancer exposed a 14.6%
rise, over three years, in the worst-case instructions for a new connection.

The formula that turns counts into cycles explains why we cannot adopt it as it is. PIX adds the
instructions, at a base rate, to the last-level misses, each charged the full latency of a miss. That
is right when misses happen one at a time. Open's walk deliberately has several outstanding at once,
so the formula would overprice it.

## 5. The memory accesses as a program: CFAR, 2024

The same group's next paper, [CFAR](https://www.usenix.org/conference/osdi24/presentation/iyer), is
the closest work we found to what mibz2 needs. It separates two questions that profilers mix: what
memory the code touches, and what that means for a particular cache.

The first answer is a *distillate*: a Python program, generated from the code, that takes the same
input and returns the sequence of memory accesses the code would make. The second comes from a
*projector*, a short program that asks one question of any distillate. One reports how the cache
footprint grows with the input. Another replays the accesses through a cache model and reports hits
and misses. A third checks whether a secret ever influences an address, which would leak it. The
first and third are each under 100 lines, and none knows anything about the code being studied.

The predictions are testable, and the paper tests them. From the footprint of one connection, CFAR
predicted how many connections each TCP stack could hold before its latency climbed:

| TCP stack | Predicted | Observed |
|---|--:|--:|
| Linux 6.5 | 28,000 | 26,000 |
| Linux 6.8 | 47,000 | 44,000 |
| IX (bypasses the kernel) | 76,000 | 72,000 |
| lwIP | 91,000 | 86,000 |

It also led to changes. In IX, a single field on a connection's fifth cache line was being read on
the fast path. Moving it into the first four let the stack hold 88,000 connections, up from 72,000,
before misses slowed it. In a research kernel, a memory-mapping call with invalid permissions touched
about 201 cache lines before failing, and 3 once the check was moved earlier.

This is the argument the proposal makes for Open, carried out on other code: a structural fact sets a
footprint, the footprint meets a cache size, and the meeting point can be predicted and then
measured.

CFAR's limits are the decoder's main features. Loops without a fixed bound suit it badly, addresses
that depend on loaded data can overwhelm it, and multi-threaded code is not a good fit. Open's walk
is an unbounded loop whose every address comes from the last load, run on ten cores. The tool also
predicts hits and misses, not latency, and we found no treatment of overlapping loads in what we
read. One of its few mispredictions came from a hardware prefetcher that it did not model.

## 6. Cost and correctness in one proof: calf, 2022

The other line of work starts from a difficulty in logic. Insertion sort and merge sort are the same
function: they return equal results for every input. In a mathematical theory of programs, equal
things cannot be told apart, so no function inside the theory can say that one is faster.

calf, introduced by Niu, Sterling, Grodin and Harper in
[A Cost-Aware Logical Framework](https://doi.org/10.1145/3498670), resolves this by making
cost an effect. A program is annotated with `step`, which charges some number of units and otherwise
does nothing. The theory then has two views of it. In one, the steps count, and the two sorts differ.
In the other, called the *extensional phase*, every step is erased, and they are equal. A theorem of
the system, *noninterference*, guarantees that the cost annotations can never affect the result. The
whole development is checked in the Agda proof assistant.

This is the arrangement that the [proof
programme](../team/research-charter/PROOF-PROGRAMME.md#59-cost-theorems-beside-correctness-theorems)
asks for when it wants a cost theorem beside each correctness theorem: one program, two statements
about it, and a guarantee that the bookkeeping for the second cannot disturb the first.

What a step stands for is the author's choice. The paper counts `mod` operations in Euclid's
algorithm, list iterations in a queue and comparisons in a sort. Nothing prevents it from counting
loads from memory.

More useful still is its treatment of parallelism. There the cost is a pair: the *work*, which is
the total, and the *span*, which is the longest chain of steps that must happen in order. Running two
computations side by side adds their work and takes the larger of their spans. **Counting loads this
way describes memory-level parallelism.** For Open's walk the work is about one load for each
retained row, whatever the number of lanes. With four lanes of roughly equal length, the span is
about a quarter of that. The application to loads is ours and not the paper's, and it leaves out one
thing the hardware imposes, a ceiling on how many misses can be outstanding.

## 7. A bound is another program: decalf, 2024

calf states a bound as a number, and its successor shows where that fails.
In [Decalf: A Directed, Effectful Cost-Aware Logical Framework](https://doi.org/10.1145/3632852),
Grodin, Niu, Sterling and Harper admit programs that
choose at random, choose arbitrarily, or read and write shared state. Take a program that keeps each
element of a list with probability one half. Its cost is different on every run, so no single number
is correct. A program that depends on stored state has a cost that depends on that state.

Their answer is that a cost bound should be another program. decalf gives every type an ordering, in
which one program is bounded by another when they behave alike and the second costs at least as much.
The random sublist is bounded by a program that draws from the binomial distribution. Ordinary bounds
are the special case in which the bounding program charges a fixed number of steps and returns the
answer: insertion sort by |*l*|², merge sort by |*l*| lg |*l*|. And since a bound agrees with its
program on the result, proving the two bounds also proves that the two sorts are the same function.

Every program bounds itself, exactly and uselessly. A good bound is a simpler program that is still
above the original, and finding one means choosing which details to drop. PIX's authors would call
that choice a resolution.

The authors list what remains open. Bounds for programs with effects can be awkward to state without
repeating much of the program. How parallel cost interacts with the other effects is not settled, and
neither is the analysis of expected cost.

## 8. The seven side by side

| Work | What describes the cost | Who writes it | What it is checked against |
|---|---|---|---|
| Vetter and Worley, 2002 | A limit on counters and timings | The programmer | Each run |
| SPL, 2012 | A comparison between methods | The programmer | A statistical test |
| Freud, 2020 | A distribution over program variables | Learned from runs | More runs |
| PIX, 2022 | A program returning cost | Extracted from source | Measured counts and cycles |
| CFAR, 2024 | A program returning memory accesses | Extracted from source | Replayed runs, and latency |
| calf, 2022 | A number, proved | The programmer | A proof checker |
| decalf, 2024 | A program, proved to be a bound | The programmer | A proof checker |

The proofs are exact about a cost model that someone chose, and say nothing about whether it fits a
processor. The systems tools are tied to a processor, and give no guarantee beyond the paths they
explored. A model of mibz2 needs both halves: relations proved about the permutation, and prices
measured on the machine.

## 9. What we should build

**Write the distillate by hand.** CFAR's tool would probably fail on Open, but its output format
would not. A program that takes the retained rows, strips and lanes, and returns the accesses, can be
written from the existing proofs. For the walk alone it is short:

```python
def open_walk(m, lanes):
    """The walk over m retained rows. An illustration, not a finished model."""
    return {
        "table_bytes": 4 * m,  # one 32-bit link a row
        "loads": m,  # the work: every row is visited once
        "chain": m / lanes,  # the span: loads that must wait in turn
    }
```

Running it beside an instrumented walk on real blocks would test it, as CFAR tests its distillates by
replaying the binary.

**Give it both numbers.** The work fixes the traffic and the span fixes the waiting. The proposal's
worked example needs both to be explained: cutting the rows by three quarters brought the table from
about 456 KB to 110 KB and made the walk only 16.5% faster. A model that multiplied misses by latency
would have promised far more.

**State its resolution,** and refuse to rank changes smaller than the alignment effect.

**Vary what we want to learn about.** More corpora and block sizes are needed before any model fitted
here can speak about data.

**Compare releases with more than their neighbours.** An occasional direct run against a much older
release would catch slow drift that a chain of single steps cannot rule out.

Two parts of the proposal have no counterpart in these papers. None of them records the alternatives
that were rejected, or why, and none asks whether a model could have judged a project's past
decisions before they were made. With 174 recorded dead ends beside 45 measured releases, mibz2 is
unusually well placed to try.

## Sources

- J. S. Vetter and P. H. Worley, "Asserting Performance Expectations", SC 2002,
  [doi:10.1109/SC.2002.10046](https://doi.org/10.1109/SC.2002.10046). Read as
  [the abstract](https://impact.ornl.gov/en/publications/asserting-performance-expectations/) and
  through the accounts in Rogora's thesis (below) and in
  [a later paper on mobile devices](https://www.raimondas.com/PerformanceAssertions.camera.4.pdf).
- L. Bulej, T. Bureš, J. Keznikl, A. Koubková, A. Podzimek and P. Tůma, "Capturing Performance
  Assumptions using Stochastic Performance Logic", ICPE 2012,
  [doi:10.1145/2188286.2188345](https://doi.org/10.1145/2188286.2188345),
  [PDF](https://research.spec.org/icpe_proceedings/2012/p311.pdf).
- D. Rogora, A. Carzaniga, A. Diwan, M. Hauswirth and R. Soulé, "Analyzing System Performance with
  Probabilistic Performance Annotations", EuroSys 2020,
  [doi:10.1145/3342195.3387554](https://doi.org/10.1145/3342195.3387554). The details here come from
  [Rogora's thesis](https://www.inf.usi.ch/carzaniga/papers/rogora_phd.pdf) of the same title and
  from the group's [2017 workshop paper](https://www.cs.yale.edu/homes/soule/pubs/hotcloud2017.pdf).
- R. Iyer, K. Argyraki and G. Candea, "Performance Interfaces for Network Functions", NSDI 2022,
  [PDF](https://dslab.epfl.ch/pubs/pix.pdf).
- R. Iyer, K. Argyraki and G. Candea, "Automatically Reasoning About How Systems Code Uses the CPU
  Cache", OSDI 2024, [PDF](https://usenix.org/system/files/osdi24-iyer.pdf).
- Y. Niu, J. Sterling, H. Grodin and R. Harper, "A Cost-Aware Logical Framework", POPL 2022,
  [doi:10.1145/3498670](https://doi.org/10.1145/3498670), [arXiv:2107.04663](https://arxiv.org/abs/2107.04663).
- H. Grodin, Y. Niu, J. Sterling and R. Harper, "Decalf: A Directed, Effectful Cost-Aware Logical
  Framework", POPL 2024, [doi:10.1145/3632852](https://doi.org/10.1145/3632852).

The papers were read through extracted text and summaries of it, not line by line. Figures quoted
here should be checked against the originals before they are relied on elsewhere.

mibz2's own figures are from the [proposal](2026-12-17-performance-model-proposal.md) and its
[release table](2026-12-17-performance-model-proposal/releases.tsv).
