---
report: 2026-12-03-cadence-local-identity.md
disposition: transient
---
Evidence and reason: a fresh checkout lacked the repository-local Git identity, so the first
workstation-rd-cadence acquisition refused before writing any lease. The participant configured the
required identity and acquired normally (session 8e57c21381bb); no lease was overwritten and no work
preceded acquisition. The refusal is the intended guard, not a fault. The file is illegible to the
sensor (name and front matter) and stays immutable on master; this receipt accounts for it.
