# Functional smoke only

Executed 3 December 2026 in a cloud container using local Rust 1.90.0 at recipe
`4eb3f72562d77de158f03dd38a875b19da744858`, active adapter source
`287341f5843dbe03fb229935a3cd1f5c7bf26655`. This is **not physical performance
evidence**; its SMOKE verdict is permanently ineligible for TRANSFERS/adoption.

The complete runner smoke builds both independent release profiles, generates
pinned v0.5.22 standard text at scale8, derives independent libbzip2 output identity,
and executes two full three-arm rounds at 1/4. Every SHA-256 and byte count agrees.
`text12.json` separately verifies candidate's native single-stream path has 12 usable
worker task slots on this exact 31750742-byte primary text, with the same SHA-256.
Repeat root/probe builds reused independent caches without the former LTO collision.

Two Rust adapter tests cover 4-stream ordered output at 1/4/8/12, 13 malformed errors
per arm/count, and post-clock system SHA parity for empty/abc/1 MB fixtures. Three
Python tests exercise complete-grid scoring and reject missing/duplicate rows,
primary regression, nonfinite measurements, incorrect bytes, primary slot shortage,
fallback, steal and A/A drift. `bash -n transfer.sh` and frontier check pass.
Physical execution retains its required Rust 1.99.1 and full registered validity.
