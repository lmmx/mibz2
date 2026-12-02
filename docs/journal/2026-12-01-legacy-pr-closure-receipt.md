claim: legacy-pr-closures
by: owner-authorised maintenance
outcome: done
evidence: docs/journal/2026-11-26-open-prs-triage/README.md; #957; GitHub PR closure records and preservation comments

**What was asked:** Execute the reviewed closure decisions, without creating another work task or removing preserved research.

**Disposition:** On 1 December 2026 the owner authorised the batch. All 49 remaining PRs were closed unmerged with the audit's pointer comments and matching audited head pins. Child PRs #656 and #659 closed before #653; #654 was already closed. The closure API did not delete or rewrite any branches or tags. No changed heads were skipped. The final open-PR query returned 50 PRs (100 at the first snapshot; concurrent #2024 also left the open queue). #145, #909 and #917 remain open, as do the merge/salvage candidates outside the audit's closure scope. No peers or new claims were recruited or created.

| Closed PR | Verified head | Preserved branch |
|---|---|---|
| [#313](https://github.com/lmmx/mibz2/pull/313) | `f1fe26f425f39bd07f1df6e8e9471ff88cbb3fc8` | `claude/agent-swarm-fable-breakthrough-0u7j4d` |
| [#497](https://github.com/lmmx/mibz2/pull/497) | `ee5b5c62a9d6980f91cc857f88e40499c7206cab` | `claude/sharp-meitner-cx0v78` |
| [#553](https://github.com/lmmx/mibz2/pull/553) | `79688e06113459e0187a09ce758640ff55603598` | `research/phrase-bwt-rle1` |
| [#562](https://github.com/lmmx/mibz2/pull/562) | `cee992969fd92736abb2c5aa2431b789eb391647` | `bench/recalibrate` |
| [#590](https://github.com/lmmx/mibz2/pull/590) | `8045ce811358070fa47afbb4c055a58aecc4ccd6` | `bench/open-return` |
| [#604](https://github.com/lmmx/mibz2/pull/604) | `23b7ae315ff82e7738889c45a1b849b9f7c1a8c5` | `bench/opend-sweep` |
| [#607](https://github.com/lmmx/mibz2/pull/607) | `cc879af74b295d10e139c5c6a704ac455756c9dd` | `research/astra-e-moonshot` |
| [#609](https://github.com/lmmx/mibz2/pull/609) | `e5f232b8db47af73585d918ee97308aaa6e1be34` | `bench/astra-e-lookahead` |
| [#612](https://github.com/lmmx/mibz2/pull/612) | `8c9640d8ab186f81a0500f48e606e0c21c2a6669` | `bench/astra-e-narrow-short` |
| [#635](https://github.com/lmmx/mibz2/pull/635) | `29436646147abcd162d15c33fe784dada67cc9f6` | `bench/open-port-2` |
| [#640](https://github.com/lmmx/mibz2/pull/640) | `9ba4416acc9911f2dbd668e6d9895be52c485a76` | `bench/recalibrate-057` |
| [#652](https://github.com/lmmx/mibz2/pull/652) | `edb3c1b8ab805f60ed1a35339f7893c038448891` | `research/nspc-prototype` |
| [#653](https://github.com/lmmx/mibz2/pull/653) | `b12b5ff83b3f38c45d759d0e9e3b216b0285d2fd` | `research/open-phase-split` |
| [#656](https://github.com/lmmx/mibz2/pull/656) | `31b77121dd126e90c0e18042858615e8551978a5` | `research/open-emit-pipeline` |
| [#657](https://github.com/lmmx/mibz2/pull/657) | `75cdfba57f2afdc73cca14520a466c6bc7491735` | `research/open-limit-preference` |
| [#659](https://github.com/lmmx/mibz2/pull/659) | `20a6e5eb7d6c016a6d2fe51890a18a4188aa8a78` | `research/open-backward-native` |
| [#664](https://github.com/lmmx/mibz2/pull/664) | `58bd0c433968ed87be962cc37c497b8cc846a3fe` | `research/open-u16q` |
| [#666](https://github.com/lmmx/mibz2/pull/666) | `ef248f786c72c55d0ff08bc0f0925a0dd6087e92` | `research/open-lrb-vec16` |
| [#707](https://github.com/lmmx/mibz2/pull/707) | `69f9f988ba5664b75dc18c4d79786ef8ce3cc677` | `bench/open-relay8` |
| [#720](https://github.com/lmmx/mibz2/pull/720) | `be71c41d76b3d38e1ecf95a70e5c28ede4ea09c9` | `bench/open-stack` |
| [#722](https://github.com/lmmx/mibz2/pull/722) | `4792f7fc65f66ad73e95e36fdd9a80c6b805018b` | `bench/recalibrate-stack` |
| [#725](https://github.com/lmmx/mibz2/pull/725) | `1aa8757501ca1887283e72af92c95fd03435d063` | `bench/emit-cost` |
| [#734](https://github.com/lmmx/mibz2/pull/734) | `e8f1afa25888059e75b5bf7f9ab76c87a8fb014c` | `perf/open-r5-stack` |
| [#735](https://github.com/lmmx/mibz2/pull/735) | `ef8e9d88c084072977d9b53b8cec05d8720e8954` | `bench/open-r5` |
| [#740](https://github.com/lmmx/mibz2/pull/740) | `3dd05e450e8fff361d431a50abbf8395c1ee0bed` | `bench/wormhole-plateau` |
| [#741](https://github.com/lmmx/mibz2/pull/741) | `d57ec321f8d8d7212898219d67a303d995ef2746` | `perf/parscan-c37` |
| [#742](https://github.com/lmmx/mibz2/pull/742) | `d022f2b66b82f9ccc13c9de61467e98e071f2d4e` | `bench/parscan-c37` |
| [#746](https://github.com/lmmx/mibz2/pull/746) | `c3718eb192649e76214eff54b3b480ef742996b8` | `bench/block-reader-on-wormhole` |
| [#749](https://github.com/lmmx/mibz2/pull/749) | `1bc8c8b8a35cf38102e1f996f9e571d765a02fca` | `bench/recalibrate-plateau` |
| [#765](https://github.com/lmmx/mibz2/pull/765) | `13a999951d672f414e763dc9e46fcefba7db513b` | `perf/mtf-u128` |
| [#770](https://github.com/lmmx/mibz2/pull/770) | `2618c54c5d6f8f6926681655acbfb8acfb2c36ae` | `perf/parscan-stream` |
| [#771](https://github.com/lmmx/mibz2/pull/771) | `584d0c2e090c7845de002a94da542746ef653a35` | `bench/parscan-stream` |
| [#778](https://github.com/lmmx/mibz2/pull/778) | `637d48b46160c17f804ff732d30109b85cda3411` | `perf/huff-table-builder` |
| [#781](https://github.com/lmmx/mibz2/pull/781) | `ad69b0c996cf339c61704ffd2c9e21420a000181` | `perf/open-route-no-mark` |
| [#782](https://github.com/lmmx/mibz2/pull/782) | `bb27b38fab2d0cc0c920a7fe81dc06ca9a52c8fd` | `perf/open-route-small-block` |
| [#783](https://github.com/lmmx/mibz2/pull/783) | `7f89772ff382e99155d22ccd030bd30d5056d7db` | `perf/open-route-adaptive` |
| [#784](https://github.com/lmmx/mibz2/pull/784) | `092908465089fe983a84c565d92087a4f2413908` | `bench/open-route-adaptive` |
| [#787](https://github.com/lmmx/mibz2/pull/787) | `7aea9ffae957cac931fb15893c41a9ddce708ab1` | `bench/squared-trace-prescreen` |
| [#821](https://github.com/lmmx/mibz2/pull/821) | `5e5495c5ea1bcc33ce5f9f27ba1c958e5333d989` | `bench/supplied-codes` |
| [#835](https://github.com/lmmx/mibz2/pull/835) | `5731db1908d58fa4a51d22baf473d2f61ccd670e` | `bench/four-arm` |
| [#838](https://github.com/lmmx/mibz2/pull/838) | `a02e59e711fc18c21df2ba38fa0238417da66456` | `bench/scan-profile` |
| [#841](https://github.com/lmmx/mibz2/pull/841) | `94cb742dfb2168c9b8aadd27246f43349e171a6d` | `bench/character` |
| [#843](https://github.com/lmmx/mibz2/pull/843) | `1dfb11c88b0a456c6efce4b8b1641d1ddbedaa2b` | `bench/character-stage2` |
| [#846](https://github.com/lmmx/mibz2/pull/846) | `793ed644c837d211b4be170de5e7d1d5af4a9dc5` | `perf/scanner-plumbing` |
| [#849](https://github.com/lmmx/mibz2/pull/849) | `97d5cfa6e69e32456e9b98c7682549e63d21da67` | `bench/kernel-count` |
| [#850](https://github.com/lmmx/mibz2/pull/850) | `a86e5d86f937cf76e060cb09d237e5aa7c409398` | `bench/scanner-plumbing` |
| [#862](https://github.com/lmmx/mibz2/pull/862) | `55a4a81d90866b1f60c76aaa95e5666bfe595766` | `bench/kernel-choice` |
| [#889](https://github.com/lmmx/mibz2/pull/889) | `e9d5e778251d4cba3d51922d29688318ef23eca6` | `bench/ideal-parts` |
| [#932](https://github.com/lmmx/mibz2/pull/932) | `1f6a578ce3c1d48c0e1ff67e43c7c87a4aa11186` | `research/pooled-scan` |

**Caveat:** The audit gives abbreviated pins for many PRs; the full heads above are the observed matching GitHub heads. GitHub's close operation does not expose an expected-head CAS; closure heads were checked against the audit and verified again in the closed PR listing. The PR closure operation did not modify any Git ref. This is a terminal execution receipt, not an invitation to reopen the triage.
