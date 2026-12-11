claim: decoder-composition--t120-piece-coded-edges
by: antigravity
outcome: done
evidence: research/composition-probes/t120-piece-coded-edges/README.md

At shipped LIMIT 16 across all 233 Wikidata blocks (26,567,581 retained visits,
209,691,304 decoded bytes), T120 piece-coded edges (4-byte `(f - x mod 2^bits, code)`
records + 12 B/64-row rank index obeying source-row bit-31 tagging and singleton
anchor cut-out) and the combined `piece x header7` arm pass the 128 Ir/avoided-fill
container bar once formation is AVX2-vectorized, while naive scalar compaction fails.

Under Callgrind 3.22 (256 KiB 4-way LL, g++ 13.3 `-O3 -march=x86-64-v3`, calibrated
within 0.03% of `header7_results.txt`):
- `piece_ip_avx2` (in-place AVX2 compaction): 3.96 Ir/entry formation (vs #3011's 59),
  35.86 Ir/visit walk, -3.03M net DLmr (-25.7%) and -2.82M net DL_total (-18.8%) for
  98.57 Ir/DLmr (105.90 Ir/DL_total; 42.11 cold-walk-only), zero extra edge-table peak.
- `piece_h7_avx2` (fused single-pass AVX2/SSE piece x header7, 3.41% escapes, 171 KB/block):
  10.45 Ir/entry formation, 46.81 Ir/visit walk, -6.50M net DLmr (-55.1%) and -5.87M net
  DL_total (-39.1%) for 117.18 Ir/DLmr (129.71 Ir/DL_total; 60.06 cold-walk-only).
- Scalar formation fails: `piece_ip_scalar` 17.64 Ir/entry (215.12 Ir/DLmr),
  `piece_h7_scalar` 31.19 Ir/entry (200.41 Ir/DLmr); 12 B separate bits+count strictly
  beats 16 B interleaved (-3.6% Ir, -4.9% DLmr).

Overlap with T124 (`2+1` sweep, PR #3012): 96.97% of T120's 12.21M good gaps align
with 2+1 cut/interior boundaries and 36.82% of 2+1's 10.74M packets stay piece-codable
in discovery ID order, yet composing them buys only 1.31M additional walk fills on the
256 KiB cliff (competing, not additive levers). On the 6 admitted blocks (`m = 895,391`),
`piece_h7_avx2` scores 141.57 Ir/DLmr (160.31 Ir/DL_total) against PR #3012's 241.66
and PR #3011's 400-413. Exact edge reconstruction, segment/assembled text, and bzip2
RLE1 CRC-32 pass 233/233 blocks plus 30 ASan/UBSan boundary/seam/overflow cases.
Both AVX2 arms remain worth queueing behind T116's physical i9 `a`; no Rust M2 port
or i9 run was attempted.

Utility: 2 — settles the T120 container screen (PASS with AVX2 formation; scalar fails)
and quantifies T120/T124 cache-cliff competition ahead of T116's physical i9 `a`.
