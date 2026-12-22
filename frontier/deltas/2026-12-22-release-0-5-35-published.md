claim: release-0-5-35
by: release-0-5-35
outcome: partial
verdict: published
evidence: [Deploy Release run 51040107778](https://github.com/lmmx/mibz2/actions/runs/51040107778), [tag CI run 51040773463](https://github.com/lmmx/mibz2/actions/runs/51040773463), preflight receipt `receipts/bench-release-preflight/20261222T102732Z-908b157b4809` (bundle `release-preflight/20261222T102738Z.tar.gz` at 4a8254f1, SHA-256 3da71657c204c67d8eb207049a6a0d8b75dbdf869d6ef52c63cab60f4b623f99, checked), [gate (b) r2 readback](2026-12-21-release-0535-gate-b-r2-readback.md), [retuned sweep readback](2026-12-22-release-0535-retuned-sweep-readback.md)

# 0.5.35 published

The release chain (#3876) set the §3.5 preflight's ready signal for the candidate f90814c8. The preflight came back VALID PASS. A hand-dispatched reconcile ran Deploy Release's verifier, which allowed the release, and dispatched Deploy Release (patch). Deploy Release tagged `v0.5.35` and `py-0.5.35` at de62367f. 0.5.35 is on crates.io, on PyPI (five wheels and the sdist, the same set as 0.5.34) and on docs.rs.

- **Gate (b) r2**, Wikidata x4 at 10 threads against 0.5.34, measured before the #3873 retune: in-memory lent 0.927 [0.896, 0.960], read 0.952; streaming read 0.958; `decode_parallel` 0.994, level.
- **§5c:** 7dd82f53 adopted lazy 6/24 at 10 unpinned threads (#3873, C6-reviewed). The sweep on the retuned candidate adopted nothing.
- **§3.5 preflight**, streaming reader, pinned, against 0.5.34: Wikidata 0.899 at 1 thread, 0.911 at 4, 0.968 at 8 and 0.995 at 10. No cell lies wholly above 1.
- **Release notes:** release-plz skipped #3858's trailer because its subject isn't a conventional commit. #3885 adds the entry and moves the which-API table to 0.5.35.
- **§3.3:** the S* features and `worker-kernel-stack` are promoted to default, and `kernel-hits` is added. Removal candidates, each in its own PR: `elim-pair33`, `spell-xmm8`, `atlas-fused-seal-wire`, `atlas-elim-v6c` and `atlas-stack`.

Full record: the gates, incidents and retention review are in `docs/journal/2026-12-22-release-0535-published.md`.

Open: the History runs (#3883), signalled at 6fc11bc3, and their readback; #3885 and the GitHub release body; the claim close.
