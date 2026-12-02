claim: synthesise
by: codex
outcome: done
evidence: PR #2234; reviewed inherited head 291ba5abff3ab4b5fa6ec61a69de32c35337af37; docs/notebook/2026-12-02-capacity-bound-contract/{README.md,verify.py,summary.json}

**Read:** The capacity qualification, original machine-capacity note, paired scratch summary, audit implementation and archived inputs; the existing recurring-claim integration procedure.
**Review:** The necessary inequality uses each candidate's own CPU demand. The eight-worker reference's 152.465 ms lower bound and 12.8522% headroom are conditional on preserving its demand, and 838.800784 ms is the ten-CPU target budget. The four scratch cells demonstrate lower process CPU with higher instructions without transferring that result to Wikidata or establishing a scheduling-only gain. The note preserves the original STOPs and makes no production or adoption claim.
**Validation:** Independently fetched evidence, checked both archive SHA-256 sidecars and reran the inspected audit: all 200 selected observations, 20 paired geometric-mean intervals and six capacity summaries reproduce byte-for-byte. Reviewed the 16-round order pairing, t interval, 12-round medians, output agreement, affinity and perf-control assertions. The audit does not independently establish every original registration validity condition; its stated scope is accurate. Existing ab.rs documents whole-process RUSAGE_SELF and the timed hashing consumer. Frontier check and diff whitespace check pass.
**Integration:** Recovered the orphaned declared-claim PR under its own reservation, merged current master, and added the exact PR pointer while leaving the recurring claim open. The integration reservation must name the final head before merge so ordinary exact-head finish-review can release it without falsely closing synthesise. Source/decoder/build inputs are unchanged from origin/master at the final merge base; only applicable frontier, identity and pre-commit checks require waiting under OPERATIONS.md.
**Sensed:** Two earlier draws lost without acquiring ownership (admission CAS race and an existing integration holder); selected another eligible recovery remedy.
**Incidents:** none in this contribution.
**Utility:** 2 | Removes one pending integration obstruction and independently checks the conditional CPU budget that guides existing architecture work.
