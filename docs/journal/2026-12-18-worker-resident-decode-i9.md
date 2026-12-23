# Worker-resident decode on the i9: a win over the wrong baseline (18 December 2026)

*Claim `worker-resident-decode`; exploratory record (no `src/` change on master). Record:
[research/explorations/worker-resident-decode/i9/READBACK.md](../../research/explorations/worker-resident-decode/i9/READBACK.md).*

The day's flagship prototype kept each worker's output in a reused, pre-touched arena and handed
every decoded block to a caller's consumer in file order, so that no whole-output buffer ever
existed. On the i9 at ten workers it passed its frozen rule comfortably. Hashing the output took
0.58 of the time of `decode_parallel` followed by the same hash. A newline index took 0.64. Every
deliverable was exact.

The rule, though, compared the prototype with decode-then-consume alone. The shipped
`StreamDecoder` already lends each block to its caller without a whole-output destination. Run in
the same bundle, it was 1.4–2.2% faster than the prototype for both deciding consumers, in both
builds and in every repetition. The gain is the absent destination: about 219,000 page faults a
call fall to about 7,000, and memory-controller traffic falls from about 5 bytes per output byte
to about 1.2. The arena adds traffic rather than removing it. Consuming a block on the core that
decoded it changes nothing for the hash or the newline index, because most blocks are drained by
another worker anyway.

So nothing goes to production. The useful finding is about scaling. Once the destination is gone,
the cliff between four and seven workers disappears. Between seven and ten workers, throughput
stays flat at about 5.6 GB/s, while memory traffic stays near 7 GB/s and CPU time does not grow.
Whatever bounds the decoder there is neither first touch nor memory bandwidth. Finding it is the
next post-mortem's question.
