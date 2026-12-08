#!/usr/bin/env python3
"""Reproduce the frozen Dec 1 primary-activity coding from pinned Git sources."""

from collections import Counter
import csv
import json
from pathlib import Path

from census import END_DATE, PIN, collect_rows, parse_args, write_json

# Manual coding of each delta's contribution, not agent time or a worth judgment.
# Exact filenames prevent an inserted or reordered row from silently changing codes.
GROUPS = {'new_algorithm_math_or_prototype': ['2026-12-01-labelled-band-composition.md',
                                     '2026-12-01-permutation-constructor-golf-top3gram.md',
                                     '2026-12-01-permutation-constructor-v7-directory.md',
                                     '2026-12-01-permutation-constructor-v8-transposed-elim-fused-wire.md',
                                     '2026-12-01-permutation-constructor-v9-bitmask-elim-preshifted-wire.md',
                                     '2026-12-01-permutation-kgram-4lane-diagnosis.md',
                                     '2026-12-01-permutation-pla-band-navigation.md',
                                     '2026-12-01-permutation-product-discovery-flat-frontier.md',
                                     '2026-12-01-permutation-sparse-labelled-coordinates.md',
                                     '2026-12-01-return-band-consumer-witness.md',
                                     '2026-12-01-synthesise-57.md'],
 'measurement_validation_or_scientific_synthesis': ['2026-12-01-atlas-consumer-witness-valuation.md',
                                                    '2026-12-01-atlas-multi-interval-and-v6.md',
                                                    '2026-12-01-ideal-parts-model-renewal-s5-audit.md',
                                                    '2026-12-01-ideal-parts-model-renewal.md',
                                                    '2026-12-01-permutation-atlas-composition-sparse.md',
                                                    '2026-12-01-permutation-atlas-v7-directory.md',
                                                    '2026-12-01-release-0523-recalibration-readback.md',
                                                    '2026-12-01-synthesise-58.md',
                                                    '2026-12-01-synthesise-59.md',
                                                    '2026-12-01-synthesise-60.md',
                                                    '2026-12-01-synthesise-61.md',
                                                    '2026-12-01-synthesise-62.md'],
 'software_integration_queue_or_release': ['2026-12-01-ideal-parts-model-renewal-pr1903-integration.md',
                                           '2026-12-01-low-thread-open-c6-review-queue.md',
                                           '2026-12-01-permutation-atlas-v7-integration.md',
                                           '2026-12-01-release-0-5-23-complete.md',
                                           '2026-12-01-release-0-5-23-published.md',
                                           '2026-12-01-release-0523-r3-preflight-pass.md',
                                           '2026-12-01-synthesise-58-integration.md'],
 'regulation_recovery_engineering_or_incidents': ['2026-12-01-blog-card-admission-shaped-integration.md',
                                                  '2026-12-01-blog-card-admission-shaped-triage.md',
                                                  '2026-12-01-blog-card-admission-shaped.md',
                                                  '2026-12-01-incident-review-39320d-39320e.md',
                                                  '2026-12-01-incident-reviews-admission-and-runtime.md',
                                                  '2026-12-01-incidents-review-3dc769.md',
                                                  '2026-12-01-incidents-review-a6bf21.md',
                                                  '2026-12-01-preflight-scope-alignment-review-handoff.md',
                                                  '2026-12-01-pulse-reconnect-drain-recovery-applied.md',
                                                  '2026-12-01-pulse-reconnect-drain-recovery.md',
                                                  '2026-12-01-recovery-producer-base-ancestry-review.md',
                                                  '2026-12-01-recovery-producer-base-ancestry.md',
                                                  '2026-12-01-recovery-projection-parity-2.md',
                                                  '2026-12-01-recovery-projection-parity-integration.md',
                                                  '2026-12-01-recovery-projection-parity.md',
                                                  '2026-12-01-take-review-inherited-merged-pr-integration.md',
                                                  '2026-12-01-take-review-inherited-merged-pr.md',
                                                  '2026-12-01-take-review-parked-consolidation-retain.md',
                                                  '2026-12-01-unnumbered-squash-classification.md'],
 'claim_admission_consolidation_or_dependency_review': ['2026-12-01-a6b-overlay-dict-route-scoped-rescue-review-cap-deferral.md',
                                                        '2026-12-01-aarch64-neon-pmull-kernels-consolidate.md',
                                                        '2026-12-01-admission-read-window-review-cap-deferral.md',
                                                        '2026-12-01-autonomous-swarm-article-owner-hold.md',
                                                        '2026-12-01-autonomous-swarm-draft-registration-review.md',
                                                        '2026-12-01-blog-card-admission-shaped-admit.md',
                                                        '2026-12-01-bootstrap-recovery-admission-retain.md',
                                                        '2026-12-01-branch-protection-declined.md',
                                                        '2026-12-01-constructor-golf-focus.md',
                                                        '2026-12-01-default-a5a6a-fast-build-pr2045-disposition.md',
                                                        '2026-12-01-default-a5a6a-fast-build-retain.md',
                                                        '2026-12-01-fallback-walk-footprint-recovery-slot.md',
                                                        '2026-12-01-flux-equivalent-peer-custody-retain.md',
                                                        '2026-12-01-ideal-parts-model-renewal-run-retain.md',
                                                        '2026-12-01-input-window-rss-trim-rescue-consolidate.md',
                                                        '2026-12-01-mtf-fold-streaming-admission-integration.md',
                                                        '2026-12-01-mtf-fold-streaming-admission-open.md',
                                                        '2026-12-01-permutation-atlas-valuation-admission-slot.md',
                                                        '2026-12-01-pulse-durable-terminal-receipts-integration.md',
                                                        '2026-12-01-pulse-durable-terminal-receipts-narrow.md',
                                                        '2026-12-01-pulse-reconnect-drain-recovery-admit.md',
                                                        '2026-12-01-queue-sensor-missing-ready-objects-consolidate.md',
                                                        '2026-12-01-queue-sensor-missing-ready-objects-integration.md',
                                                        '2026-12-01-scanner-adaptive-seam-composed-admit.md',
                                                        '2026-12-01-scanner-post-a3-current-dependencies.md',
                                                        '2026-12-01-scanner-post-a3-primary-readback.md',
                                                        '2026-12-01-segmented-fused-postwalk-powered-consolidate.md',
                                                        '2026-12-01-u8-syms-handover-build-retain.md'],
 'editorial_writing_publication_or_coverage': ['2026-12-01-autonomous-swarm-article-draft-publication.md',
                                               '2026-12-01-autonomous-swarm-article-draft-rev1.md',
                                               '2026-12-01-autonomous-swarm-article-draft-rev2.md',
                                               '2026-12-01-autonomous-swarm-article-draft-rev3.md',
                                               '2026-12-01-autonomous-swarm-article-draft-review-2.md',
                                               '2026-12-01-autonomous-swarm-article-draft-review.md',
                                               '2026-12-01-autonomous-swarm-article-draft.md',
                                               '2026-12-01-complementary-bottlenecks-v0523-update.md',
                                               '2026-12-01-editorial-ideal-parts-v0523-balance.md',
                                               '2026-12-01-editorial-leaner-expander-coverage.md',
                                               '2026-12-01-editorial-release-0523-r3-preflight.md',
                                               '2026-12-01-editorial-sparse-coordinate-contract.md',
                                               '2026-12-01-editorial-synthesise-58-not-news.md',
                                               '2026-12-01-inverse-bwt-navigation-sparse-coordinates-update.md']}

CODING_NOTES = {'2026-12-01-atlas-consumer-witness-valuation.md': 'Atlas import includes independent source/numeric audit.',
 '2026-12-01-atlas-multi-interval-and-v6.md': 'Atlas import includes independent source/numeric audit.',
 '2026-12-01-autonomous-swarm-draft-registration-review.md': 'Registration review enables the '
                                                             'owner-requested essay; coded as administrative '
                                                             'disposition, not prose production.',
 '2026-12-01-constructor-golf-focus.md': 'Constructor focus decision uses substantive source-boundary '
                                         'reasoning.',
 '2026-12-01-ideal-parts-model-renewal-run-retain.md': 'Run-readiness consolidation involves technical '
                                                       'ownership/test scope.',
 '2026-12-01-permutation-atlas-composition-sparse.md': 'Atlas catalogue import includes a reproducible '
                                                       'source audit.',
 '2026-12-01-permutation-atlas-v7-directory.md': 'Atlas valuation includes exactness test and source audit.',
 '2026-12-01-preflight-scope-alignment-review-handoff.md': 'Intended release-tool integration instead '
                                                           'diagnosed an ownership blocker and created its '
                                                           'repair claim.',
 '2026-12-01-release-0523-recalibration-readback.md': 'Scientific evidence readback also completed a release '
                                                      'gate and queued preflight.',
 '2026-12-01-scanner-post-a3-current-dependencies.md': 'Dependency consolidation includes substantive source '
                                                       'and hardware-plan corrections.',
 '2026-12-01-scanner-post-a3-primary-readback.md': 'Dependency consolidation includes source audit and240 '
                                                   'primary rows; could be coded scientific audit.',
 '2026-12-01-synthesise-57.md': 'Named synthesis, but delivers a new unbounded mathematical witness with127 '
                                'exact finite checks.',
 '2026-12-01-synthesise-58-integration.md': 'Integration includes independent numeric/source '
                                            're-verification.',
 '2026-12-01-take-review-parked-consolidation-retain.md': 'Consolidation action proved a concrete permanent '
                                                          'deadlock; coded as recovery diagnosis.'}

def main():
    args = parse_args(__doc__)
    all_rows = collect_rows(args.repo)
    selected = [row for row in all_rows if row["date_label"] == END_DATE]
    by_filename = {Path(row["path"]).name: row for row in selected}
    filenames = [name for group in GROUPS.values() for name in group]
    if (len(selected) != 91 or len(by_filename) != 91 or len(filenames) != 91
            or len(set(filenames)) != 91 or set(filenames) != set(by_filename)):
        raise ValueError("Pinned Dec 1 record set differs from the 91 manually coded filenames.")
    ids = {Path(row["path"]).name: index for index, row in enumerate(selected, start=1)}
    rows = []
    for category, names in GROUPS.items():
        for name in names:
            row = by_filename[name]
            rows.append({
                "id": ids[name],
                "path": row["path"],
                "category": category,
                "claim": row["claim"],
                "utility": row["utility"],
                "coding_note": CODING_NOTES.get(name, ""),
                "summary": row["summary"],
                "url": f"https://github.com/lmmx/mibz2/blob/{PIN}/" + row["path"],
            })
    rows.sort(key=lambda row: row["id"])
    write_json(args.output / "dec1_coded.json", rows, ensure_ascii=False)
    with (args.output / "dec1_coded.csv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    summary = {
        category: {
            "records": len(names),
            "share_of_records": round(len(names) / 91, 4),
            "utility": dict(Counter(by_filename[name]["utility"] for name in names)),
        }
        for category, names in GROUPS.items()
    }
    write_json(args.output / "dec1_summary.json", summary)
    print(json.dumps(summary, indent=2))
    print("UTILITY BY DATE")
    for date in sorted(set(row["date_label"] for row in all_rows)):
        print(date, dict(Counter(row["utility"] for row in all_rows if row["date_label"] == date)))


if __name__ == "__main__":
    main()
