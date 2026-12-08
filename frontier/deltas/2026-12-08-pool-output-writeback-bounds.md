claim: decoder-composition--pool-output-writeback-bounds
by: claude-code
outcome: done
evidence: research/composition-probes/pool-output-writeback-bounds/{README.md,measured.tsv,analyse.py,blocks_x4.tsv,block_sizes.rs}; bundles oracle-crossing-{timeline,pooltrace,pool8} on the evidence branch (SHA-256s in the README)

**What was asked:** take one, preferring lead 0 (the ~16 ms whole-block pool gap), without a
workstation slot or a pool intervention while lead 0a's diagnosis runs, leaving a bound or
counterexample others can use.
**What I found:** (1) of the nine-worker pool's +158 summed core-ms over the stream decoder, the
replayed walk carries +134 (85%); against the floor at equal concurrency the non-walk stages are
equal (249.7 against 242.9). Stages outside the walk can recover at most about 2.7 ms of the 16.
(2) The pool writes back 1.006 GB a decode against 0.232 (stream) and 0.277 (floor); symbols and
run records together dirty 0.33 GB, so at least about 0.67 GB of the pool's write-back is output
lines, which barely reach DRAM in the other two. (3) Counterexample: the floor holds as many output
bytes waiting (1.58 against 1.78 MiB, time-averaged) and under decode (6.55 against 6.27), with as
many decoders active, yet writes 0.73 GB less; the "10.5 held blocks" are mostly runts (46% of
blocks are under 1.2 KiB). (4) Replaying the pool's traces through the stream decoder's recycling
policy (pool only blocks of 64 KiB or more, take after the front) moves at most 0.06-0.20 GB of
output out of long reuse; the replay reproduces the pool's 36/32 fresh buffers exactly. (5) Direct
placement into a destination dirties 838.8 MB of distinct lines and must write back at least
0.82 GB a decode, so it cannot remove this traffic under lending.
**What changed:** the investigation record only. No decoder source, queue entry, frozen verdict or
lead ordering changed; no benchmark ran.
**Gap:** unchanged (accounting; ms figures are per-worker shares of summed time).
**Next:** for 0a's readback: held output bytes at the default window are already near the floor's,
so a traffic change under the window sweep would not be explained by waiting bytes alone. Remaining
untested pool-versus-floor differences: Huffman reading on the decoding cores, the output buffer
taken before Huffman reading, and which core last held a recycled buffer.
**Incidents:** none.
