# What must cross a cut in RLE1? A boundary-state pilot

Investigation `grothendieckian-synthesis--rle1-boundary-state-pilot` (owner and Dot, 7 December
2026): one bounded automata-theory pilot, the seed for a `spin-arb/automata-theory` repository.
No decoder change, timing or swarm.

**The rule.** mibz2's RLE1 finish (`src/rle.rs`, `unrle_scalar`): four equal bytes, then a count
byte adding 0 to 255 further copies; the run counter restarts after the count; a block that ends
after a run's four bytes with no count is refused (`RunUnfinished`). It is modelled over an
alphabet `{0, ..., q-1}` with a count byte `v` meaning `v` further copies. **Checked:** the
counting automaton with states `S`, `(c, 1..3)` after one to three equal bytes `c`, and `P(c)`
after four (`4q + 1` states) agrees with the transcribed scalar rule on validity and length for
every input up to length 12 (`q = 2`, 8,191 inputs) and 8 (`q = 3`, 9,841 inputs).

**The method.** For a consumer `f` of whole inputs and a prefix `w`, the *residual* of `w` is
what every continuation `s` still owes once the output guaranteed by `w` (the minimum over
continuations for a count, the longest common prefix for bytes) has been delivered. Output
already delivered, and bytes already counted, never cross the cut: only the residual does. Two
prefixes need the same boundary state exactly when their residuals agree (Choffrut's
minimisation of subsequential transducers, *Minimizing subsequential transducers: a survey*,
TCS 292 (2003), building on Schützenberger's subsequential functions, 1977). `pilot.py` computes
residuals exhaustively over bounded prefixes and continuations. It then builds the minimal
transducer from them (states, transitions, the output each transition commits, the final
outputs) and checks that transducer against the reference rule on every input. It also gives,
for every pair of states it keeps apart, the shortest continuation that separates them
(`separations.tsv`). The functions take any consumer of words over a finite alphabet; RLE1 is
the instance here.

## What each consumer observes at the end of the input

| consumer | at end of input | minimal boundary states |
|---|---|---|
| length | the decoded length; valid blocks only | `3q + 2` (8 at `q = 2`, 11 at `q = 3`) |
| bytes | the decoded bytes; valid blocks only | `4q + 1` (9, 13): the decoder's own states |
| length with streaming error | the count `unrle_scalar` delivered, then OK or `RunUnfinished` | `3q + 2` (8, 11) |
| bytes with streaming error | the bytes `unrle_scalar` wrote (those before an unfinished run's first byte), then OK or `RunUnfinished` | `4q + 1` (9, 13) |
| bytes with block-atomic error | the bytes and OK, or `RunUnfinished` alone (libbzip2 refuses the block) | **no finite number**: 127, 501, 1,949 classes for prefixes up to 6, 8, 10 (`q = 2`) |

**Checked**, for `q = 2` and `q = 3`: the class counts are stable as prefixes lengthen (prefixes up
to 10 and 7, continuations up to 6 and 5). Each finite minimal transducer reproduces its
consumer on every input up to length 12 (`q = 2`) and 8 (`q = 3`). Every pair of its states has a
separating continuation of length at most 3 (36, 28, 78 and 55 pairs; at most 1 for the
streaming-error bytes consumer).

**Proved (length forgets the pending byte).** From `P(c)` the next byte `v` is a count: it adds
`v` to the length and returns to `S`, whatever `c` was. So every `P(c)` leaves the same job for
every continuation, and a length consumer can merge them; it can merge nothing else. **Checked**
for `q = 2, 3`; the formula `3q + 2` for general `q` (770 for real bytes, against the decoder's
1,025) is **conjectured**, the merge half proved and the distinctness half checked only for
`q ≤ 3`. A length consumer still has to know the byte inside an unfinished run. Whether two
more bytes complete a run depends on whether they equal it.

**Proved (block-atomic errors have no finite boundary state).** After any prefix, one
continuation ends inside a run (four equal bytes and no count), so the block is refused; another
finishes validly and outputs the prefix's bytes. These outputs share no prefix, so no byte can be
delivered before the end, and the residual of a prefix contains everything it decoded. Prefixes
with different decoded outputs therefore never share a state. **Checked:** `(01)^n` for `n = 1..6`
give six distinct residuals, each with nothing guaranteed. In Choffrut's terms this consumer is
not subsequential (its variation is unbounded): an obstruction to streaming over unbounded input.
A block capped in size (as bzip2's are) can be buffered whole, but that is a storage cost of up to
the block, not free streaming; the alternative is to speculate and retract. With streaming errors the same information costs nothing extra (`4q + 1` states,
the decoder's own).

## Interval summaries: knowing the state is not knowing the place

A cut in the middle of a block, decoded in parallel, does not know the state it enters in. The
summary an interval must carry is then a map from entering states, and Choffrut's quotient
(which assumes a known start) does not give it.

**Checked (the state does not determine the count).** The words `010` and `0010` (`q = 2`) send
every entering state to the same leaving state, `(0, 1)`. They emit different numbers of bytes,
and the difference is not one constant: 1 more from eight entering states, the same from
`(0, 3)`. So a summary that recovers the decoder state, which is the analogue of finding the bit
boundary, has not found the place in the output, even up to a global offset.

**Checked (the count does not determine the state).** A constant run `c^n` never synchronises:
its state map always has five images (the phase modulo 5 of four bytes and a count), for every
`n` up to 20. Yet the number of bytes it emits is independent of the entering state for every
`n` when `c = 1` (each count byte adds exactly one copy), and for `n` divisible by 5 for
`c = 0, 2`. Two summaries are needed, and neither implies the other.

Over all words up to length 12 (`q = 2`) there are 154 distinct state maps and 282 distinct
state-and-count maps up to a global offset (215 and 523 for `q = 3`, length 8); neither count is
claimed closed.

## What Choffrut gives, and what it does not

- **Gives:** the canonical smallest exact state for a left-to-right consumer that already holds
  the delivered output, with its transitions and committed outputs. It also gives a test (bounded
  variation) for whether any finite such state exists.
- **Does not give:** the summary of an interval entered in an unknown state, which parallel
  decoding needs. That is a transformation-monoid question, measured above but not minimised.
  It also gives nothing about costs, since the smallest state need not be the cheapest handoff.
  And it says nothing useful for consumers that are not subsequential. Block-atomic errors are
  the example: they are impossible to stream, yet cheap in the interval view, because the verdict
  depends on the leaving state alone.

## Reproduce

```sh
python3 pilot.py > /tmp/report.txt && cmp /tmp/report.txt report.txt   # rewrites separations.tsv
git diff --exit-code separations.tsv
```

Python 3.10 or newer, standard library only, about 40 s.
