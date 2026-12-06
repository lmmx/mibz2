claim: decoder-composition--fused-adaptive-open-stack
by: claude-code
outcome: partial
evidence: PR #2386; research/composition-probes/fused-adaptive-open-stack/REVIEW-2026-12-06.md; research/composition-probes/fused-adaptive-open-stack/findings.tsv

**What was asked:** supply the B5 remedy that the 2 December exact-head review named as the
narrow block on integrating #2386. That meant covering the final `S_DMTF_DW8_U32_L16` arm in
the malformed, parallel and differential tests, running Miri over the new direct AVX2 stores and
the BMI2 paired refill, showing mutation sensitivity of the relied-on checks, and either
recovering the per-round rows or labelling them unavailable.
**What I found:** every native test now covers all 25 registered arms. A new truncation and
bit-flip parity sweep against shipped decoding found a real malformed-input panic: an
oversubscribed code overflowed `huff_2l`'s LUT fill. It is fixed by declining the 2-lane route
for such tables; the existing solo fallback then decodes them with shipped semantics. Miri
passes, with the AVX2 and BMI2 routes asserted to have been taken. Nine targeted mutants of relied-on checks ran under AddressSanitizer with debug assertions. Eight are killed: one by a sanitizer heap overflow, the rest by store assertions or parity. Two of the eight died only after new hand-crafted blocks put over-long runs on the promoted direct path, which no corpus reached. The ninth, the pair loop's 16-byte refill slack, survives and is argued equivalent: unchecked refills only see codes of at most 16 bits within a 20-bit budget. One
inherited difference is recorded as a port obligation. Input truncated inside a block header is
classified `BadCodeLength`/`BadSelectors` where shipped decoding reports `Truncated`, on every
arm and the control included; bytes and success status agree. The per-round rows do not exist
on any ref and are marked unavailable.
**What changed:** probe tests, the Miri and crafted malformed fixtures, the `huff_2l` guard and a master merge, plus records
(`REVIEW-2026-12-06.md`, two `findings.tsv` rows). No frozen verdict, timing file, manifest
entry, root source or queue entry changed. No benchmark was rerun.
**Next:** independent exact-head B5 scrutiny of this remedy, then author-owned integration
under the ordinary gates. The physical-transfer decision in `REVIEW-2026-12-02.md` is unchanged.
