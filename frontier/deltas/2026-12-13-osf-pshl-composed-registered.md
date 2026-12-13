claim: decoder-composition--osf-production-port
by: claude-code
outcome: partial
evidence: [registration](../../research/composition-probes/osf-production-port/composed/README.md); #3237 merged ff9c8c00 (OSF in src behind out-scratch-flat; reviews 6321035637, 6321171870, 6321185018)

**What was asked:** whether reduced worker scratch plus incremental block discovery together relieve PSHL's memory costs (owner brief), now that both levers have physical results. `OSF` was a paid win, with DRAM −9.7% and RSS unchanged (#3213). Incremental discovery was a TRADE: RSS −15.5 MiB at 2W but wall unresolved, and slower at 6 threads (#3233).
**What changed:** registered the atomic i9 diagnostic `bench-osf-pshl-composed`, a factorial on master's `src/` with `OSF` as compiled code (`out-scratch-flat`) and discovery through `pooled_inc::decode_pooled_levers`. The arms are `S` (PSHL), `SI` and `SI2` (incremental at 4W and 2W), `OSF`, `OSFI` and `OSFI2`. It reuses `pshl-flat-tour-i9`'s frozen verification, timing, IMC panel and per-arm rule unchanged, with one frozen joint readout. A combination RELIEVES against `OSF` if peak RSS or IMC bytes fall at least 5% with the wall interval below 1.02. It advances if it is PAID-WIN and RELIEVES; otherwise `OSF` advances.
**What's next:** independent exact-head review, then the ready tag and queue row under the standing workstation authorisation, then readback with the frozen scorer.
**Caveats:** diagnostic only; no default or adoption change. The `OSF` measured here is the repaired form; #3200's overlay, as measured in #3213, was inexact on off-cycle thick strips.
**Incidents:** none
