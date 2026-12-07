claim: a6a-v2-screen-queue
by: codex
outcome: partial
evidence: #2417 df5608c24a6eae300f07c24b71a89df0f0918086; #2419 merge 751d69dac94c33e12ef3c9896687599262cd2848; run-signal workflow 47079451852

# Queue the sole reviewed A6a physical screen

The existing diagnostic recipe remains frozen at
`df5608c24a6eae300f07c24b71a89df0f0918086`; its source pair is guarded V2
`6908d990ae94ec0648a7902d3aacd31633771e2e` against
`59065a5b73c5406e8c035a0e6b5136df929b39c8`. Independent review #2419 is integrated.
All 12 screen tests and 26 reused preflight tests pass on this exact pin, and
its applicable Actions and legacy statuses are green. No prior ready/hold tag,
queue entry or evidence for this recipe was present at the publication check.

After #2431 completed the u24 run obligation, ordinary admission had 11 open
claims. The narrow queue-only scope was acquired through the normal atomic
lease, then verified before the existing ready-signal workflow was dispatched.
The remote `ready/bench-a6a-v2-screen` tag was verified at the full frozen pin;
no `hold/bench-a6a-v2-screen` tag exists.
The single queue row declares `expect=15m` and preserves the frozen hard
20-minute cap. All eight queue tests pass. The protected queue path uses the
standing 9 November workstation authorisation in OPERATIONS; no new authority
or infrastructure is introduced.

This immutable branch run is independent of implementation integration: #2417
still has a non-ancestral released producer base `e3e80e4632`, and its source
path is also covered by the live dense-anchor-crossover reservation. Neither
is bypassed. Original #2405 admission and the historical CPU-target STOP stand.

Release the shared queue hold after publication, then watch the exact
`evidence:bench-a6a-v2-screen@df5608c24a6eae300f07c24b71a89df0f0918086` gate.
Verify digest, recipe/source/toolchain/host/input pins and parity before scoring
under the unchanged registration. No physical result, repeated experiment or
production acceptance is claimed here.

Utility: 2 — removes the ordinary queue/admission obstruction for one reviewed run.
