claim: decoder-composition--u8-handover-current
by: claude-code
outcome: done
evidence: research/u8-handover-current 10dcddaaf034de71e73b29e11e90859dd1ba625c (candidate), bdaf2ef1 (registration); research/composition-probes/u8-handover-current/data/

# The u8 symbol handover is no longer a worker-side lever

- **Question:** on current master, does handing the workers one byte per symbol (`SymBuf`), instead of widening to `Vec<u16>`, cut paid decoder CPU? The question was frozen before data.
- **Built:** #1343's byte-staged scanner, with its flush made generic over a `SymSink`, plus `ffac2b97`'s worker kernels carried over. Branch only, with zero merged `src/` edits. All tests pass; 14/14 byte parity and 14/14 identical malformed-input errors at 1 and 4 threads.
- **Frozen verdict: INCONCLUSIVE.** Wikidata CPU ratio, candidate over base, 15 paired rounds on a 4-vCPU VM: 1T 1.045 [0.989, 1.105] and 4T 0.970 [0.938, 1.004] under default codegen; 1T 1.011 [0.959, 1.066] and 4T 1.002 [0.955, 1.051] under JCC-32B. No interval reaches the PASS bound, and none reaches the STOP bound.
- **Exploratory instruction counts settle the direction.** Wikidata needs 0.9956× the instructions, text 0.988× and random 0.942×. The whole saving is the scanner's removed widening. The worker kernels execute as many instructions as before or more: `front_avx2_u8` 243.0 M against 240.2 M, `mtf_avx2_compact` 166.06 M against 166.08 M. The claim's predicted halving of the front's first pass does not appear as executed work.
- **Memory:** peak RSS falls 2–4.5% on Wikidata at 4 threads and 7–8% on random and records, below the §2 memory-gain bar.
- **Consequence for `u8-syms-handover-build` (idea, unchanged):** this evidence does not support spending an admission slot on it as a cross-station CPU lever. Only the scanner-side `SymSink` flush removes measurable work, mainly off Wikidata.
- **Side observation:** the parallel route's in-place RLE1 memmoves 23.8% of Wikidata's output bytes to open at most 193 bytes of growth. A small emit offset would remove that pass, about 1% of worker CPU, estimated and not timed. It is recorded in `findings.tsv` for a future claim.
- **Limits:** VM only, without a PMU. Instructions are not i9 time; L3 and bandwidth effects at 8 workers were not measured.
