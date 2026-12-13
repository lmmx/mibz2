# Pricing the two-ended delimiter reader's last stage

Seat A's first exchange turn ([journal entry](../../../../docs/journal/2026-12-08-exchange/2026-12-10-2120-seat-a-ends-price.md)). Container diagnostic on a shared 4-vCPU Intel Xeon (2.30 GHz, 2 MiB L2 per core), g++ 13.3 `-O2 -march=x86-64-v2`, one thread, warm, minimum of 7 repetitions per block. Not i9 evidence, no production change.

- [dump.py](dump.py) compiles a transient copy of the unchanged [leap/forest prototype](../../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap/forest/forest.cpp) with [dumpsink.hpp](dumpsink.hpp) added. For each of the 233 blocks and both markers it writes the compiled phrase table and pool, the forward edge table, the seam words, the wiring sends in DFS order and an FNV-1a hash of the prototype's decoded output. It requires the prototype's CSV to match byte for byte.
- [bench.cpp](bench.cpp) re-implements wiring, the walk and the block CRC as release code (`-DNDEBUG`, no assertions in the timed paths). Every arm must reproduce the prototype's output hash, the same bytes as the one-ended reader and the block CRC on every block, or the run fails.
- [results/](results/) holds per-block times (ns), totals per run, edge and byte, and Callgrind instruction counts for the colon arms.
- [reproduce.sh](reproduce.sh) `WINDOWS SCRATCH` reruns everything (about 1 min, plus about 5 min of Callgrind).

Arms are described at the top of `bench.cpp`. `+f` and `+g` walks copy words in 32-byte over-copy chunks (right-aligned on the right) while the gap between the ends exceeds both words plus 64 bytes, and exactly otherwise. Plain `one`/`two` use libc `memcpy` of the exact length. `+b` fuses the prototype's byte-serial CRC (inverse steps on the right).
