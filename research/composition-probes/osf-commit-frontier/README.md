# OSF committed prefix

Development overlay on 0.5.29. The first working checkpoint carries a
single safe speller and keeps the edit cursor in the worker. No TLS,
configuration, extra edit buffer or grant lookup. Only an actual owned
pooled Runs decode can arm it. A raw inversion, a rejected admission or
a failed anchor proof uses normal semantics. A failed proof after
evacuation forces a fresh inversion from records. The result CRC still
goes through the ordinary stored block CRC and stream verifier.

Use Rust 1.99.1 and the verified Wikidata input in W. Run in this
directory. The optional test command uses Cargo's locked test dependencies.

```sh
d=/tmp/new-commit
mkdir "$d"
bzip2 -dc "$W" > "$d/ref"
python3 -B stage.py "$d" stock earn port commit
python3 -B measure.py "$d" "$W" "$d/ref" 4 16 371940 "$d/screen.log" stock earn port commit
python3 score.py "$d/screen.log" stock
python3 -B test.py "$d/test" commit
python3 -B profile.py "$d/diag" commit
taskset -c 2 "$d/diag/read" "$W" "$d/ref" 1 </dev/null 2>"$d/profile.log"
python3 profsum.py "$d/profile.log"
```

All four timing arms use the same forced four-worker route at a
four-CPU VM quota, excluding the hardware dispatch question. The
unchanged decoder and exact d8963038 earned overlay are stock and earn.
Port preserves the earlier CRC policy. Commit separates the final-byte
boundary from the CRC register's complete cache-line groups. Validate
every byte in a separate process before timing, then consume all loans
with the wrapping LE64 sum through EOF and destruction. RSS is each
process's cumulative high water, so later values are correlated.

On the first screen no paid separation. Commit / earn wall 1.0113
[0.9126, 1.1206], port / earn 0.9981 [0.9116, 1.0929]. See data/.
The replay takes the actual raw writes of 233 blocks in 22,405 regions
and times their copy and repair inside the worker. It checks every
variant's bytes and all computed CRCs. Sums of per-block medians over
nine rotations after warmup were 29.011 ms paid, 19.282 with granted
complete token tuples, 19.462 with no CRC, 10.903 with both changes.
Feeding precorrected bytes in one copy plus CRC took 16.614 ms and
whole-block unmodified in-place repair took 37.774 ms. Diagnostic only.
Both search and checking justify a trial to combine those reads.

The replay's room bound of n + 512 is specific to this corpus. The
decoder itself bounds speculative growth separately. Profiles use
a separate build and never participate in a paid comparison.

## Disposition

Keep **port** as the smaller, grant-free way to test the paid
d896303846e3cad3d8af8f03af878770754d31c9 result on a production
path. Its 8 KiB checkpoints advance the CRC through the entire
irrevocable prefix. The alternate commit grid at a 16 KiB lag has
no incremental paid win here. No independent i9 result for either
port. The reader times include reading and consuming all 838,800,784
decoded bytes from resident input. See the earlier [physical
readback](https://github.com/lmmx/mibz2/pull/3473) for the original
construction's different pin and evidence.

The only extra implementation paid for by the replay was a disposable
search-and-fold diagnostic. The 70-line [trial at 4fafbafa3](https://github.com/lmmx/mibz2/tree/4fafbafa36c3a9604c6133ee78aefe1b604a8c7f/research/composition-probes/osf-commit-frontier)
was exact on the replay, but cost 69.086 ms against 31.424. Inspection
showed both field powers were still evaluated dynamically per region.
[Forcing constant evaluation](https://github.com/lmmx/mibz2/tree/763dbede1520ccf3c5b827080e4421e04bd94458/research/composition-probes/osf-commit-frontier)
cut this to 31.425 ms against 28.548 paid in that same replay.
A late overlap with direct-spell-fused-clmul-settlement became visible.
Stop this implementation. Keep the historical branch pins for diagnosis,
with no inclusion of that unsafe diagnostic in the safe overlay, no
safety certification for it and no run request. All replay columns
price diagnostic pieces, including the supplied-token arms. They do
not add to, or replace, a whole comparison.

```sh
python3 -B score.py data/screen.log earn
python3 -B profsum.py data/profile.log
python3 -B profsum.py data/fused-runtime-powers.log
python3 -B profsum.py data/fused.log
python3 -B test.py "$d/test-port" port
```

The proof of progress uses complete RLE1 tokens. On the first unresolved
run the planner keeps the undecidable suffix in the same byte buffer.
The next append starts at the possibly shortened or expanded
destination, with a separate count of raw rows. Only bytes with
final values enter the checksum. If a still-live tape would be
overwritten, or a cycle ends short, normal inversion starts from the
original run records. Tests cover every binary input through length
13 at every split and bytewise, page-edge cases with count 0, 1 and
255, retry across a live tape, off-cycle strips, scalar and detected
kernels and the full library tests.

Both library builds completed on CPUs 0–3 with 255 passed, 0 failed
and 6 ignored each. [Port](data/test-port.log) and
[commit](data/test.log) use the same seam and retry tests. Neither
build contains the historical fused diagnostic.
