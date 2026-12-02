# Independent consumer-witness audit

Scope frozen before independent execution: audit the immutable prebuilt consumer
receipt merged by #2060, its registration ancestry, archived summary arithmetic,
representation accounting and frozen Q1/Q2/Q3 decisions. Reproduce its synthetic
exactness checks and exhaust all ternary strings of lengths 1 through 6 against
all six anchor families and five consumers. Run no new timings or corpus builds.
The benchmark archives medians/minima/maxima, not individual repeat values; this
audit must not claim to reconstruct the seven repeats or independently reproduce
the historical machine's performance. Current C0/E0/E/g must remain unknown
unless actual matched current-default measurements are present.

Run `python3 research/permutation-valuation-probes/2026-12-01-consumer-witness/audit.py`.
Fetch `research/return-band-consumer-bench` by name if its pre-squash objects are
not present. `summary.json` is the retained arithmetic audit, not new timings.

The independent Rust exactness attempt stopped before compilation because Cargo
is absent in this runtime (incident `2026-12-01T202256Z-4db810`). No independent
synthetic/exhaustive result is claimed. The unexecuted temporary test wrapper is
not shipped; exactness coverage remains the original archived attestation, with
consumer code inspected independently. This limitation also prevents a fresh
current-default price in this checkout; it is not an experimental STOP.
