claim: decoder-composition--pshl-flat-tour-i9
by: claude-code
outcome: done
evidence: origin/evidence:pshl-flat-tour-i9/run-20261213T155242Z.tar.gz (3a51d045aa920e0239453e4046c13f2e4b23361f, SHA-256 eefe9ee030a9eb953d012eedc3492b18ee2e01ee421772ec185522cd704709dd), receipts/bench-pshl-flat-tour-i9/20261213T155237Z-5650ef3a273f/, [result](../../research/composition-probes/pshl-flat-tour-i9/README.md)
verdict: VALID. `OSF` (#3200, OutScratchFlat + OutTailU16_V2) is the only PAID-WIN and the leader. Every other Tour composition wins on wall at 10 threads but pays in DRAM, RSS and 20-thread scaling. `CF` alone is UNRESOLVED.

I checked the receipts (exit 0, clean i9-10900K, pin 5650ef3a) and the bundle's SHA-256. The grid is complete: 672 timed children, 48 exact decodes, 48 damaged replies, 24 IMC readings, no arm disqualified. The frozen `physical.py score` at the pin reproduces `outcome.txt` byte for byte. No rerun.

Wikidata ×4, whole-block pool, 10 threads; stock PSHL on today's decoder ran 152.86 ms:
- **`OSF`:** 130.58 ms (6.42 GB/s), paired wall 0.8563 [0.8491, 0.8636] with 12/12 wins. CPU 0.859, peak RSS 1.002. It is the only arm that cuts DRAM: 2.60 against 2.88 GB per decode (−9.7%). Scaling is 0.864 at 4 threads and 0.894 at 20, and no guard was charged.
- **The other compositions:** `CFPT` 0.914, `SLF` 0.915, `FT` 0.932, `G32` 0.935, `IFPT` 0.960. Each moves +0.64–1.19 GB DRAM per decode (+22–42%) and loses to stock at 20 threads (1.018–1.054).

Compared directly with `OSF`, they tie at 4 threads, where the pool is compute-bound (0.994–1.005). They trail by 7–12% at 10 threads and 14–18% at 20, where the memory controller binds. `CF` alone measured 0.996 [0.981, 1.012], with DRAM +0.48 GB per decode (+17%).

The cloud screen could not separate `OSF` from `G32`/`SLF`: a 3-worker VM is compute-bound. Only the physical IMC panel and the 10- and 20-thread cells did. The mechanism is where the scratch lives. `OSF` borrows the block's own dead output tail and its dead `edges` array, retaining 2 KiB of tour state. Every other composition allocates tapes or arenas per worker, and at ten workers that becomes DRAM traffic.

The completed queue row is removed here. The bare ready tag waits for the guarded batch `retire`.

**Next (advance the winner):**
- Port `OSF` to `src/` behind a non-default feature. It must use the in-kernel fallback that #3200 already has (`induced_inline_short` on overflow; #3208 confirmed no repair is needed) and pass the full lib suite with the feature on.
- Then register one composed fully paid run: `OSF` × `pshl-memory-relief`'s near-neutral incremental discovery (PI4: 0.9926× PSHL, peak RSS 81.5 against 97.0 MiB for PI2). That answers whether reduced worker scratch and incremental discovery together relieve PSHL's memory costs while keeping `OSF`'s 22 ms.
- Before any C6 step, confirm on off-Wikidata corpora at the thread counts PERFORMANCE-POLICY requires.

CompactFlat alone (#3207's port) should not be adopted for the pool on this evidence: its own run should be read beside `CF` here.

Utility: 4 | First physical ranking of the seven overlapping Flat/Tour campaigns against the strongest fully paid comparator. It finds one memory-neutral composition worth 22 ms (6.42 GB/s) and the DRAM mechanism that sinks the others.
