module

public import LeanBwt.EndToEnd.Bridge
public import LeanBwt.EndToEnd.Theorem
public import LeanBwt.EndToEnd.Witnesses

/-!
# Integrated End-to-End Formal Specification of `mibz2`

Umbrella barrel module exporting:
- `LeanBwt.EndToEnd.Bridge`: bit-reader & framing unification (`FrontEnd` ↔ `BackEnd` ↔ `Parallel`),
  `Settlement` ↔ `BackEnd` RLE1+CRC unification, concrete `BodyParseOutcome` instantiation
  (`parseFrontEndBody`), and all-routes single-block equivalence (`decodeBlock_all_routes_eq`).
- `LeanBwt.EndToEnd.Theorem`: concrete `Parallel.BlockOracle` instantiation (`concreteBlockOracle`),
  lockstep `BackEnd.decodeBzip2Streams` = `decodeStreamsExecutable` = `Parallel.seqDecode`
  unification, exact bit-consumption characterization (`ValidBzip2Trace`), master entry-point
  theorem (`mibz2_end_to_end_spec`), malformed-input specification (`mibz2_malformed_input_spec`),
  and single-block roundtrip corollary (`mibz2_single_block_roundtrip_spec`).
- `LeanBwt.EndToEnd.Witnesses`: pure kernel-checked (`rfl`/`decide`, zero `native_decide`)
  non-vacuity witnesses on real `bz2.compress` single/concatenated/malformed/speculative streams.
-/
