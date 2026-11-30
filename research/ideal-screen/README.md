# Paired ideal-parts screen on the shipped decoder plan

This is the single-arm child for the four-factor diagnostic in the
[model renewal](../../frontier/claims/ideal-parts-model-renewal.toml).
Each invocation starts a fresh process. It accepts the all-real arm, four
singles and six pairs in S/M/R/D order (scanner, move-to-front and RLE2,
RLE1 and CRC, delivery). Construction awaits consumer-faithful replay.
The emission oracle from the historical matrix is outside this screen.

```sh
cargo build --manifest-path research/ideal-screen/Cargo.toml --locked --release
bin=research/ideal-screen/target/release/ideal-screen
python3 research/ideal-screen/smoke.py "$bin"
"$bin" corpus.bz2 8 SM EXPECTED_OUTPUT_SHA256
```

Supply the lowercase SHA-256 of the **decompressed** corpus, obtained
independently. The untimed reference pass uses the system's `sha256sum`.
All three passes call `BzReader::parallel` with the requested threads and
inherited affinity. The child records the actual thread count, window, lazy
kernel and service/pipelined selections and checks that they agree across
passes. The historical driver's forced lazy worker count bypassed these choices.

1. Record all three replay stores in every arm. Check output bytes against the
   reference digest, block coverage, holes and conflicts.
2. Time one decode from reader construction through reading and dropping the
   reader. The compressed input is already resident. The output reader reuses
   a 256 KiB buffer. Each selected replay must handle every block with zero
   real executions. Delivery discard must copy zero bytes and account for every
   byte and block.
3. Repeat the selected arm outside the timer. Hash read bytes for real
   delivery, or hash discarded blocks in delivery's check mode. Check the
   digest and timed-versus-check work counts. Emit a JSON row only on success.
   The caller must retain failed process exits and timeouts as failed arms.

The smoke test covers two concatenated streams and checks an incorrect digest
and unsupported factors. This is a correctness fixture. Hardware use still
needs a frozen recipe for the corpus and exact pin, randomized complete paired
rounds, fixed placement, clock and cache controls, removed-work traces and the
independent real-decoder control. The wall in a standalone smoke row is not a
renewed performance price. For the paired analysis, use
[`model_pressure.contrasts`](../../frontier/tools/model_pressure.py) on
normalized rows with the round and ideal factor list from the frozen plan.
