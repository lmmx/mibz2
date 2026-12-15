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
