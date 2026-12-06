claim: decoder-composition--rle1-boundary-summary
by: codex
outcome: done
evidence: research/composition-probes/rle1-boundary-summary/README.md; research/composition-probes/rle1-boundary-summary/probe.py; research/composition-probes/rle1-boundary-summary/results.json

**Question:** Can compact exact RLE1 boundary transfers remove serial expansion dependencies between independently emitted walk chunks?
**Result:** A five-case transfer composes associatively, computes disjoint output offsets, and preserves scalar bytes plus partial output on `RunUnfinished`. The reference expands chunks in reverse order to check independence. All 43,691 exhaustive partitions, 18,943 associativity cases, 72,775 arbitrary-state cases and 1,000 seeded cases pass.
**Obstruction:** Constant-byte chunks rotate five pending phases forever, disproving any universal fixed synchronization prefix. A separate summary pass plus expansion costs 2.0031–2.0044 transitions/encoded byte on three source-text fixtures, not a native decoder speedup.
**Rescue:** Closed-form homogeneous-run summaries pass 9,728 cases across all byte values and 1,000 composed-run cases. Descriptor discovery remains paid; literal-heavy input does not become cheap by relabelling it as runs.
**Scope:** Standard-library reference only; no production edits, unsafe code, native timing, CRC composition or full-decoder corruption claim. Source-byte census is not the primary benchmark corpus. Frozen prospective contract and reproducible results are in the investigation directory.
**Next:** Existing composition investigations can cache summaries during labelled-word/run production and price real producer + prefix + expansion against contiguous RLE1; no hardware queue/adoption claim justified yet.
**Sensed:** Recovery acquisitions refused on live reservations; selected distinct composition work without editing their paths.
**Incidents:** none
**Utility:** 2 | Adds an exact composable boundary operation and a counterexample that prevents unsafe fixed-prefix assumptions; native value remains unpriced.
**Enjoyment:** 3. **Strain:** 1.
