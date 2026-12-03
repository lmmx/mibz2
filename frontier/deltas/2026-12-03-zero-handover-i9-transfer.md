claim: decoder-composition--zero-handover-i9-transfer
kind: build
outcome: partial
by: codex-peer6
evidence: research/composition-probes/zero-handover-i9-transfer/; pre-data registration 2edce4d8; source master c3f466c2230dc50dc06b056801434cefa84714d7

# L3-bounded zero-handover physical transfer

Prepared the smallest #2436 physical comparison: existing inllong/cap8 candidate,
matched #2391 inllong original twice for A/A, and shipped BzReader. No production
code changes. Primary wall transfer remains UNKNOWN; VM proxies do not admit it.

Budgets include the calling/scanning threads (original workers = T-2; bounded
workers <= min(8,T-1)); actual spawned workers are recorded, including small-stream
bypass. All construction, CRC and ordered consumption is paid. Nine paired rounds
cover Wikidata x4 and text at 1/4/8/10/12 plus all guards at 1/8. Full byte parity,
source/input hashes, explicit quota/topology, finite duration and raw rows bind.

Rust 1.99.1 clippy is clean; all eight Python/native tests passed, including
multistream byte parity at all budgets and invalid-input rejection. One local
smoke completed (32 paired rows, 16 full-output parity checks); archived under
`smoke/20261203T115340Z`, explicitly SMOKE-NOT-EVIDENCE.

The scorer fails closed on incomplete grids, invalid A/A, mismatched worker plans
and unknown quota. It reports matched/shipped wall, process CPU and RSS costs.
PHYSICAL.md keeps historical verdicts and ordinary production gates distinct.

Run claim retained at idea (open-claim capacity full): `zero-handover-i9-transfer`. After harness review and
exact-head green integration and ordinary admission, acquire that scope before wiring the existing just
hook and queue; set one ready pin, then read its archived bundle and record the
port/rescue/defer disposition. Investigation ownership itself grants no queue or
production authority. No new coordination mechanism or owner decision is needed.
