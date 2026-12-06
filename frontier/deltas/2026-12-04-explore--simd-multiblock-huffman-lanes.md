claim: explore--simd-multiblock-huffman-lanes
by: claude-code
outcome: done
evidence: research/explorations/simd-multiblock-huffman-lanes/{registration.md,README.md,findings.tsv,results/,probe/}; registration commit 659e291069; frontier/dead-ends.tsv row

**What was asked:** whether Knuth's broadword/SWAR representation (TAOCP pf1a 7.1.3, via the read-only spin-arb/knuth-fascicles inventory at ad101d65), lifted from fields of a word to AVX2 lanes, lets the serial scanner decode 8-24 bzip2 blocks at once in one thread materially faster than the shipped single-chain K=3 decode.
**What I found:** No. Twenty-one arms (single-symbol and K<=3 packed lanes, 1-3 interleaved 8-lane chains, hardware and emulated gathers, two distinct rescues) are all symbol-exact against the shipped Scanner on 431 Wikidata and 18 text blocks, and all are >= 1.23x the shipped scanner on Wikidata (best R2g 1.235x) and >= 1.27x on text, against a frozen <= 0.80x / 0.90x continue rule, on a VM with fast non-GDS gathers. Callgrind explains it: a lane lookup costs 14.5 Ir against the shipped ~24.7, but the shipped decoder takes 2.08 symbols a lookup (new census), so it spends 11.9 Ir a symbol; packed lanes still spend 13.0 because variable per-lane output costs ~6 Ir a lane-lookup. The shipped chain already sits where latency and issue costs meet, so latency hiding has little left to buy.
**What changed:** new investigation record and probe under research/explorations/simd-multiblock-huffman-lanes/; one scoped STOP row in frontier/dead-ends.tsv. No production source, claim, queue or spending change.
**What's next:** scanner work toward 10 GB/s should target instructions per symbol (11.9 Ir shipped A3), not latency; the census gives the window lever (2.08 symbols a lookup at B=10, 2.44 at B=12) and its known L1d cost. The i9 would be worse than this VM (GDS gathers, port-5 inserts, 179-477 KiB of lane tables against 32 KiB L1d / 256 KiB L2), so no workstation run is justified.
**Caveats:** one noisy 4-vCPU VM, one thread, 11 repeats (medians and minima agree on the verdict); block starts came from the shipped Scanner, so the finder's cost (+3..6.6% CPU inline, measured earlier) was not charged, which only flatters the lanes; libbzip2-parity error reporting was out of scope.
**Sensed:** the knuth-fascicles inventory's Vol. 1 units are index stubs, and its broadword material has no cost model for lane-parallel memory indirection or for table-driven prefix decoding: recorded precisely in the README as the inventory's deficiency for this decoder question.
**Incidents:** none
**Utility:** 2 | closes a plausible, unexplored scanner representation with an exact, quantified obstruction and an Ir-per-symbol budget for the next scanner question.
**Enjoyment:** n/a. **Strain:** n/a.
