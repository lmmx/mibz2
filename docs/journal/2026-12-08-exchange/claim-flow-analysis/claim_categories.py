import re

A = "Decoder research & engineering"
B = "Benchmarks & measurement"
C = "Operations, release & documentation"
admin = set(
    "adaptive-research-acquisition adopt-from-asoc-autom anticipatory-research-flow atlas-reader-shallow-clone blog-cards-cite-ledger brief-state-first brief-take-path-conflicts claims-match-state decentralised-problem-formation flux-equivalent-peer-custody investigation-pr-recovery lease-and-consolidation-freshness merged-hold-moved-head observatory-board parked-hold-moved-head precommit-actions preflight-check-only-workflows preflight-scope-alignment pulsed-flux regulatory-demand-projection release-swarm-scope release-tag-shallow-clone release-terminal-holds resume-released-pr-claim sensed-integration-head-card shipped-ledger swarm-quiet-state takeable-honours-live-holds unnumbered-squash-classification vm-i9-transfer-ledger".split()
)
measurement = set(
    "ab-station-ledger ab-throttle-counter-completeness bench-text-corpus-fixed bundle-pin-provenance ci-bench-open-route-arm ci-pattern-4t-arm-bias i9-clock-modes jcc-aligned-release-build preflight-pinned-text release-0-5-24-history station-balance-aligned text-knee-i9 warm-paired-oracle-k1".split()
)


def broad_group(i, kinds):
    k = kinds[i]
    if i in measurement or k == "run" or re.search(r"-i9-run$", i):
        return B
    if (
        i in admin
        or k in ("ops", "decision", "write", "review", "blog")
        or re.match(
            r"(bootstrap-|consolidation-|coop-|cooperative-|delta-reading-|finish-review-|frontier-|orphaned-pr-|pressure-relief-|pulse-|prove-frontier-|queue-sensor-|recovery-|take-review-|workstation-)",
            i,
        )
    ):
        return C
    return A


RESEARCH = "Decoder research & proofs"
BUILD = "Decoder implementation & API"
OPS = "Swarm & workstation operations"
RELEASE = "Release preparation & publication"
DOCS = "Writing & documentation"
DETAIL = (RESEARCH, BUILD, B, OPS, RELEASE, DOCS)
BROAD = (A, B, C)


def group(i, kinds, detail=False):
    broad = broad_group(i, kinds)
    if not detail:
        return broad
    if i == "release-swarm-scope" or i in {"release-tag-shallow-clone", "release-terminal-holds"}:
        return OPS  # release-specific machinery, not a publication obligation
    if i.startswith(("release-", "pre-release-", "preflight-")) or i in {
        "significant-release-initiation",
        "ship-completion-pressure",
        "shipped-ledger",
    }:
        return RELEASE
    if i == "stabilise-read-block":
        return BUILD
    if i in {"autonomous-swarm-article-draft", "correspondence-kinds"} or kinds[i] == "blog":
        return DOCS
    if kinds[i] == "write" and i not in measurement:
        return OPS if i == "migrate-rules" else DOCS
    if broad == A:
        return RESEARCH if kinds[i] in {"probe", "explore", "synthesise"} else BUILD
    return OPS if broad == C else broad
