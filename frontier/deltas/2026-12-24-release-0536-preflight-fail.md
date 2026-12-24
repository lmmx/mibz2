claim: release-0-5-36
by: front-ranks-i9-queue
outcome: partial
verdict: preflight-fail
evidence: origin/evidence 59c7d4b6, release-preflight/20261224T060616Z, sha256 1486e3253fed090c2641cbb827e92436d69bf9519d8b827d0bf31ce7d106fe82; queued at db4638be, candidate 06f2cce2d3761bfaf1ba151aa2fd870a1956e42b, base de62367f42d7912b58bc93cbffe32e556aa2a11a

# 0.5.36 preflight at 06f2cce2: VALID FAIL on Wikidata at 8 threads

The frozen judge, rerun offline, gives the recorded verdict: `wikidata 8T 1.0182 [1.0078, 1.0287]`, medians 42.45 and 41.85 ms. No other cell fails. The verdict stands; section 3.5 blocks publication of this candidate, and it is not to be re-run to chase a pass.

**What the two archived binaries show.** `ab-base` and `ab-candidate` in the bundle were disassembled and compared function by function, ignoring link addresses. Of 1,759 functions, 3 differ:

- `BzReader::parallel_in_memory`, the function #3910 changed, which the preflight's streaming reader does not call;
- `ab::gen` (the harness's generator) and `PageSettlement<true>::settle`, both the same size. `settle`'s instructions are the same and only its addresses differ; `ab::gen`'s difference was not inspected.

So this cell runs the same decoder instructions in both arms. What did change is where code sits: 295 functions, `settle` and `Pass::grow_edges` among them, moved by 48 bytes within a 64-byte line. Code placement or chance could each give 1.8%; this run cannot separate them.

**Disposition (owner, 24 December, decisions.md):** no waiver and no repeat. The candidate is retired and 0.5.36 is requalified with #3628. If the combined candidate fails too, the mechanism is investigated; the function comparison above is the place to start.

incidents: none
