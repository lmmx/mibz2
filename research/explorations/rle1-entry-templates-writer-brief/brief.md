# Five entry templates let a compressed phrase cross a run boundary

**Writer brief · ready for review · 10 December 2026 · do not publish.**

## The question and the news

How can a decoder prepare a compressed phrase once when the phrase's first byte may mean either a literal or a repeat count, depending on what came before it?

The useful finding is an exact, small interface. For a nonempty bzip2 RLE1 phrase beginning with byte b, all 1,025 possible incoming streaming states fall into five cases for its exit state and output length. The December exchange strengthens that interface into output templates: four fixed strings and one parameterised head fill followed by a fixed tail. These compose through a phrase grammar. A decoder can therefore describe state-dependent output without retaining a separate expanded phrase for every possible preceding byte.

This is a discovery brief about representation and composition. It is not a report of a shipped decoder improvement. The mathematical idea is a specialization of finite-state transducer composition, not an invention of transducers or prefix scans.

Suggested title: **A compressed phrase needs only five run-length entry templates**.

## Why this is a separate story

The [leaner run-length expander](https://lmmx.github.io/mibz2/blog/2026-11-30-leaner-run-length-expander/) explains SIMD neighbour comparisons, wide stores and measured production gains. This brief answers a different question: what information must cross a phrase boundary before any implementation is timed? Link to that post for the format's run rule; do not repeat its hardware results as evidence for this theorem.

The [four-lane traversal article](https://lmmx.github.io/mibz2/blog/2026-11-28-four-lanes-forward/) explains independent pointer chains. It does not establish state-independent RLE1 chunk decoding. The [derived-BWT article](https://lmmx.github.io/mibz2/blog/2026-12-06-the-derived-bwt/) supplies the broader idea of replacing byte walks with reusable words.

Coverage was checked at master `cae52bc5cc3cff0d8d35d90b2b90c19ef5249499`, blog tree `e9a587d0550dea87f66769411687df48e40dfb84`: 79 dated posts, all blog cards, repository draft/outline leads, and 46 open PRs from the GitHub API. Searches covered five-case/template language and RLE1 state, count-byte and phrase-boundary mechanisms, followed by the closest source and post readings. No competing writer brief or blog card for this finding was found. Existing research on five-case summaries and cut/glue remains its evidence, not work to repeat. Recheck the live board and PRs before assigning a writer.

## Opening and worked example

Start with the run rule, not the algebra. bzip2 writes four equal literals, then a byte saying how many **additional** copies to emit. The four literals have already been emitted before the count arrives. A phrase boundary is allowed to fall just before that count.

Use this exact byte example. `02` means the numeric byte value two, not the printable character “2”.

```text
Encoded bytes:       A A A A | 02 B
State at the cut:    waiting for a count of A
Output before cut:   A A A A
Output after cut:            A A B
Whole output:        A A A A A A B
```

Decoding the right phrase from reset would instead output the two literal bytes `02 B`. Its length is two from reset and three from “count of A pending”. A phrase length without its incoming state is insufficient.

Now display the five cases for a general nonempty phrase W = bV:

| Incoming condition | Output description |
|---|---|
| Reset, or a different preceding byte with no count pending | One fixed string |
| One preceding b | One fixed string |
| Two preceding b bytes | One fixed string |
| Three preceding b bytes | One fixed string |
| Count pending for byte x | b copies of x, then V decoded from reset |

The last row is a **parameterised template**, not a single fixed string shared by all x. Once its head fill is emitted, the external byte is forgotten: the suffix and final state are fixed. A one-byte phrase has an empty suffix and resets after consuming the count. An empty phrase is a separate identity operation, preserving the incoming state.

Diagram specification: draw five input lanes feeding one phrase box, four labelled “fixed output” and the fifth split into “repeat external x, b times” plus “fixed tail V”. Draw a second phrase box to its right; the first box's exit state selects the second box's lane, and the first output length supplies the second's offset. Label this a semantic diagram, with no timing or cache claim.

## Explain why it works

After the first literal b, every reset/different-byte entry has become the same state: one b has been seen. The three matching streaks are three individual possibilities. Every pending-count entry consumes b as a count and resets, regardless of the identity of its previous byte. That proves the five-case state/length classification for every suffix; it does not depend on a short synchronisation distance.

For consecutive phrases U then V, apply U's summary to the incoming state, apply V's summary to U's exit, and add the two lengths. The five representatives for U suffice even when V partitions its inputs differently. Ordered composition is associative. A grammar can carry this interface at each join; an output grammar also carries the fixed strings and the parameterised fill. Repeated phrases can be handled through the finite orbit of template states.

First-occurrence copying is an application to explain in one paragraph: emit a decoded template into its final destination once, record that completed interval, and copy later occurrences. Same encoded word alone is not permission to reuse bytes: the entry template, and any pending fill byte, matter. This application has a real cost ledger—constructing summaries, grammar records, dispatches, output writes and copy-source reads—and short or cold copies may lose.

## Evidence for the writer

All repository links below are pinned to the assessed master; read the whole linked argument before drafting.

- [Five-case action theorem, proof, composition and counterexamples](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/frontier/atlas/products/2026-12-02-rle1-five-case-summary.md). Establishes exact exit-state/output-length actions and carefully separates them from payload/CRC equality.
- [Reference and frozen test contract](https://github.com/lmmx/mibz2/tree/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/research/permutation-product-probes/rle1-five-case-summary). Includes full-byte incoming-state fixtures, reduced-alphabet exhaustive tests, composition, powering and an independent parser. Use its raw run records for exact test counts if needed.
- [Output-template argument, 8 December 20:00](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/2000-chatgpt.md), section 1. Gives the parameterised fifth output template, grammar composition and conditional emitter comparison. Ignore unrelated colouring and budget material for this article.
- [Independent five-template check and remaining copy-length question](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/2000-claude.md). Reports 259,216 word/entry pairs over random words of length up to nine and alphabets of two to four letters.
- [Executable checker](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-routing-and-spelling/rle1_template_check.py). Re-run for this brief: `259216 word/entry pairs: violations of the five-template classification 0`. This finite check supports the argument; it is not exhaustive over all byte words.
- [Cut/glue synthesis](https://github.com/lmmx/mibz2/tree/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/research/synthesis/cut-cocycle-decoder). Related work to cite for boundary-state consequences, not a separate article commission or a reason to redo the research.

## What the result establishes—and what it does not

Established: a five-record state/length interface for every nonempty encoded phrase; constant-record ordered composition; a five-template description of decoded outputs with a parameterised pending-count head; a constructive way for a grammar to carry these cases. Keep the proof and the finite check visibly distinct.

Not established: that arbitrary phrase boundaries can be decoded from reset; that all inputs synchronise after a bounded prefix; that equal length/exit records imply equal bytes or CRC; that constructing the summaries is free; that the proposed emitter beats LF traversal; a parallel implementation, end-to-end speedup, i9 result or production adoption.

The zero-byte stream is a useful guardrail: reset and the four zero-run phases rotate in a five-cycle, so no universal fixed lookahead erases the phase. Also, the one-byte word `ff` emits 255 As from a pending A and 255 Bs from a pending B: same length and exit, different payload and checksum.

The checker models phrase-level streaming semantics. A pending state is legal at a chunk boundary but an unfinished-run error at whole-stream termination. Do not infer complete malformed-container behaviour or production partial-output equivalence from these checks.

## Review questions and handoff

1. Can a reader explain why the fifth template is parameterised, rather than 256 fixed strings?
2. Does the worked example count only newly emitted bytes on each side of the cut?
3. Are the state/length theorem, output-template extension and prospective copying application kept separate?
4. Does every proposed performance sentence either have paid empirical evidence or remain explicitly a hypothesis?

This is an unpublished brief. No site file, navigation entry, publication-stage card or production code changes. A writer should retain the question and worked example, refresh evidence/coverage, then seek review of the resulting draft under the owner's no-publication instruction.
