# decoder-composition--whole-output-parallel-placement

**Question.** Under `decode_parallel`'s whole-output contract (`&[u8] -> Vec<u8>`, verification
outside the timed region), does placing each decoded block at its final offset from several
copier threads beat the shipped single-reader first-touch assembly (#3294)? Each copier
first-touches and copies its own blocks; the reader only carves destinations in order and
recycles buffers. The question is asked on Wikidata x1/x4 at 10–20 threads on the i9, and
text and the guards must not regress consequentially.

**Why this, not the pool again.** #3340's readback (frozen BLOCK) found that on the i9,
Wikidata whole-output wall is about 91 ms per 210 MB, about 2.3 GB/s, with or without the
pool. That time is bound by producing fresh output, not by decoding. In the shipped
assembly, one helper thread takes every page fault and one reader thread does every copy.
This probe leaves the decoder (`StreamDecoder`) exactly as shipped, so it repeats neither
#3317's nor #3340's configuration.

**Evidence so far (session VM, 4 vCPU; diagnostic only, no i9 claim).**

- **Fresh-output production scales with threads.** `fault_scaling.rs`
  (`results/vm-fault-scaling.txt`), over 210 MiB of new capacity:

  | | 1 thread | 2 threads | 3 threads | 4 threads |
  |---|---|---|---|---|
  | fault + copy | 2.60 GB/s | 4.98 GB/s | 6.63 GB/s | 7.40 GB/s |
  | touch only | 3.05 GB/s | 4.98 GB/s | 7.20 GB/s | 8.49 GB/s |

  The one-thread rate is about the i9's observed whole-output ceiling.
- **The arms agree byte for byte.** `src/main.rs` runs the shipped `decode_parallel` and
  the placement assembler (`pN`, N copiers) in one binary, rounds alternating, and checks
  each output's length and fold outside the timed region.
- **4 threads on 4 vCPUs cannot show the effect, by construction.** Decoding is CPU-bound
  there: 733 ms of CPU against 209 ms of wall.
  (`results/vm-4vcpu-wikidata-x1-t4.jsonl`):
  - p3 measured 0.953 [0.908, 1.001] and p1 measured 1.111.
  - This regime is not the target.

**Next.** A production port in `src/whole.rs` under a production claim, with B5 tests and
Miri. Then a frozen §2c i9 screen: the candidate against the shipped first-touch body in
one ab build, Wikidata/text/random at 4/8/10/12/20 threads.
