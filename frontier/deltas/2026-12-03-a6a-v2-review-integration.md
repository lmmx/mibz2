claim: decoder-composition--a6a-v2-wall-screen
by: codex
outcome: partial
evidence: PR #2419 at aca6cce771a89a6525ddf548cb3a5b12476c251c; PR #2417 at df5608c24a6eae300f07c24b71a89df0f0918086

# Preserve the reviewed run's existing registration for integration

The independent review records PROCEED for the sole physical screen at the exact
#2417 implementation head. Its applicable overnight Actions and legacy status
checks are green. No target result exists and the historical CPU-target STOP stands.

Ordinary `take-review a6a-v2-i9-screen` refused because the run's claim card existed
only in its implementation PR, not on master. The producer's hold is released.
The existing review investigation was independently reacquired through its normal
programme path. This integration also preserves the run's existing card verbatim
from `df5608c24a6eae300f07c24b71a89df0f0918086`, SHA-256
`e62f5e5843fd258d419befcf0672762b98f219950493886f123af19e899a8a78`.
This records the already reviewed run and its unchanged scope; it changes no
implementation, frozen registration, ready signal, queue entry or ownership tool.
`frontier.py check` passes with zero errors and warnings.

After this record is integrated, the existing `publish-screen` continuation must
acquire the ordinary run's integration reservation, verify exact-head gates, and
publish the frozen recipe through ordinary queue ownership. Returned bundle
verification and its frozen verdict remain owed. No physical result is claimed.

Utility: 2 — preserves independent review and removes the missing-card dependency.
