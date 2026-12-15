# Inverse computational design · validation handoff

**15 December resumption** — [Current notebook and reproduction](dec15/README.md). The frozen handoff below remains the 13 December record.

**Paused at the owner's request on 13 December 2026.** This is the isolated `research/inverse-floor` branch of `lmmx/mibz2`. All paths in this note are relative to `research/inverse-floor/` unless prefixed by the repository root. [PLAN.md](PLAN.md) is the chronological design ledger, including original hypotheses, corrections and rejected approaches. CR a completed at `0c6693466b9ff62f5bff0a28cda2fbf132776ad4`. No next cycle, spending request or relay turn is open. Resume only on explicit owner instruction. The previous outer authorization was through 15 December 2026 at 17:27:50 UTC, subject to the execution deadline. Recheck the applicable boundary on resumption.

## First decision for the validation phase

**Independently confirm the low-worker island regime on the i9.** The supplied destination has a registered measurement of **44.1778 ms**. The most informative exploratory result is **26.2079 ms with five workers**. The gap is large even with the same order and commands. Its cause matters to any constructive design because issuing useful work and keeping output local may impose competing requirements.

Preserve the original 12 paired shuffled rounds and scoring as historical evidence. A new prospective validation would need its own reviewed recipe and queue authorization. A discriminating comparison would keep grouping, guards, reader, stream boundaries, verification, initial loan extents and complete byte consumption fixed. Compare 5, 7 and 9 workers, recording actual issuer, reader and worker placement, active loan footprint, initialization, wait and separate corrected memory traffic for **each** width. The original counter pass omitted 5 and 7. Account for sibling occupancy. [Seat D's scanner experiment](https://github.com/lmmx/mibz2/blob/9e7f61681/research/composition-probes/scanner-edge/README.md) demonstrates placement sensitivity in a different paid reader. It does not identify the cause here. No new physical job has been submitted.

### Physical evidence and readback

Workload is Wikidata ×4, 838,800,784 decoded bytes, fold 2207528678264994632. Target 83.88 ms. Historical fully paid baseline 151.92 ms. Neither experiment below establishes a fully paid 10 GB/s decoder.

| Evidence | Result and qualification |
|---|---|
| Supplied island program, i9-10900K | P grouped 9 workers 44.1778 ms vs I single dense finish 62.4656 ms. Paired P/I .71161 with third to tenth order statistics [.70448,.71420]. All 12 below 62.19 ms, none below 40 or 30. |
| Exploratory same grid | F grouped 5 workers 26.2079 ms, S grouped 7 workers 26.4819 ms, C single 9 workers 28.8863 ms. No promotion to the registered result. |
| Fully paid sentinel tour, i9-10900K | Default 10 requested threads, T 156.4591 ms vs matched C 158.4235 ms. T/C .98711 [.95773,1.00329], CPU .91078, RSS 1.08993. **STOP** under the frozen wall and RSS gates. Stronger serial .87842 and W3 .87592 ratios did not transfer. |

**Island source** at `3acd4f7f594d89ae4105f8dbb266320b400c1ae8`, root [research/composition-probes/island-loans-i9/](https://github.com/lmmx/mibz2/tree/3acd4f7f594d89ae4105f8dbb266320b400c1ae8/research/composition-probes/island-loans-i9). See README.md, main.rs (prepare, render, run and fold), lap.rs, tape.rs, cursor.rs and physical.py. Rust 1.99.1 on the physical host. Actual output stores, RLE1 expansion, CRC from bytes, combined checks, grouping, threads and ordered consumption paid. The 301,331,820 B logical ×4 ordered program, identifying the count positions, first allocation and warmup are supplied or excluded. The dense preparation diagnostic alone took 2.88154 s for **one** copy. Repeated, idle-corrected system-wide traffic medians I 1.9333 GB, C .4515 GB, P 1.2640 GB are separate measurements with different observation windows. They do not measure compulsory DRAM traffic. See [offline replay](physical-island.py) and [all summaries](physical-island.log).

**Paid source** at `6c65738016f404c58a8fcaa6a8a9b575f0e73739`, root [research/composition-probes/sentinel-tour-paid/](https://github.com/lmmx/mibz2/tree/6c65738016f404c58a8fcaa6a8a9b575f0e73739/research/composition-probes/sentinel-tour-paid). See PROTOCOL.md, build.py, driver.rs, sentinel.rs, lean.rs and physical.py. [Offline replay](physical-tour.py) · [summaries](physical-tour.log).

**No workstation readback pending.** #3090 retired the island row at `1eb989c38c69f2c0fe3571168bffc8046345f2c4`. Signal retirement workflow 48994037127 succeeded. #3075 retired the tour row at `8c95a3b2fbb16783abea4de752e07e25afa52470`. Both research holds and both queue holds show `released = true` in their retained lease.toml files. No retry. Both replay scripts were run again at pause and matched the committed logs byte for byte. With full Git history, from the research directory, these commands only rescore existing evidence.

    git fetch origin master evidence
    python3 -B physical-island.py | diff -u physical-island.log -
    python3 -B physical-tour.py | diff -u physical-tour.log -

| Attempt on origin/evidence | End receipt commit | Archive commit |
|---|---|---|
| receipts/bench-island-loans-i9/20261212T154128Z-3acd4f7f594d | `c67a58d1142631f8c9e1113fb68e629b09bf7562` | `742303ee207cb6ba6cdcfe37489931636061a626` |
| receipts/bench-sentinel-tour-paid/20261212T130901Z-6c65738016f4 | `8ab109583727dc253f5a330f83de224563c32d40` | `9edf6cd9f258be767e11fb46cfbdff389dc6b50c` |

Archive paths and SHA-256 values are in the corresponding evidence.json and the historical root frontier/deltas/2026-12-12-{island-loans-i9,sentinel-tour-paid}-readback.md files. If independent scoring differs, preserve the original bundles, pin, units and host record and resolve that discrepancy before interpreting any comparison.

## Mathematical validation and implementation transfer

**Highest priority for proof review.** [Two-swap theorem](gaporder.md), commit `efeced977374db823bdc0a4fadf150ea7dc0467c`. Review the repeated-type opposite peak in particular. The exact shortest raw window inventory forcing order on the large blocks is 254 to 10,527 letters, median 3,665. Two methods agree. Uniform inventories are a different grant from complete compressed inputs. At one shorter, a different full lap always needs at most four L changes. Only 12 chosen large examples even survived the run and code-width filters. Their CRCs were not granted as evidence of legal alternatives. [Adaptive extension](uncross.md), `0c6693466b9ff62f5bff0a28cda2fbf132776ad4`, establishes a lower bound of 133,554,313 intervals when closed interval histograms and a primary alone must identify the primitive message. This is a bound on the size of that mathematical partition. An implicit evaluator need not do an action for each interval.

**Actual compressed witnesses.** [Probe proof](separation.md), `6c338b7a5c1e339681641c312c3fe0b1afc4b830`, and [whole local views](observations.md), `5eb1f214317b78aaefbffaeea15f84f11d90efe0`. 15,597 legal alternatives independently replayed through libbz2 and the explicit lap. At least 63.14866 arbitrary 32-byte observations on average for independent requests for 32 output bytes, 65.19509 for the canonical wire, under the stated common facts. Sharing discoveries can collapse the charge. Even with **257 annotated steps at every rank**, all complete atom spellings and sizes and true stored checks, 341 alternatives survive on 175 large blocks. See [extent arithmetic](extents.md) and [the earlier anonymous projection](pivot.md). A 17-step replay exposed six internal thick-flag differences inside literal gaps in two examples. The stricter family removes both. All underlying receipts remain.

**Implementation transfer.** [Concurrent first discovery](convergence.md), `992c9d0ea69aa4f45cd43d56c8f84fdd05ce77fe`, and [growing output](growing.md), `ccf23f4b1d9f927ad91925f7fda5349364964474`. Read entrant.hpp, growing.hpp, leafloan.hpp and [effect.md](effect.md). A real output can acquire words directly into pages during discovery. The same operand can carry a donor address and CRC information. The grant is a 242,814,776 B weighted partition per copy with no supplied itinerary. Expansion classification, entropy and construction of that grant remain outside this timing. At eight lanes and stride 256 abstract slot efficiency is 90.99%. Actual VM scheduling and storage variants failed to beat direct traversal. A paid implementation would need to produce or bypass the weighted strips during real acquisition, maintain page ownership and verified release, and price any required contiguous copy. Avoid inferring a speedup from slot counts.

**Other limits worth preserving.** [Eleven dependency levels](antichain.md), `97e537db228dbafdcd10e7d9c0d8f90bfc418cb2`, and [unpatched in-output chains](occupation.md), `6d29e010d7b79055bebbbffa5de35bff0157d15f`. Cheap construction in isolation did not secure an overall advantage. [Conditional cache models](residency.md), [three-way ordering](three.md), [delivery](delivery.md), [name choice](choices.md), [return words](returns.md) and [diagonal count acquisition](fibre.md) expose specific assumptions that a different computation can evade. None supplies a universal time floor. [PLAN.md](PLAN.md) includes the earlier negative results and exact recipes.

### Reproduction from the checkpoint

Use a separate checkout for regenerating tables since scripts write their named results. C++20 with assertions, Python 3, Bash, gzip, libbz2 and x86 AVX2, BMI2 and PCLMUL where requested by the scripts. Rust for the original wire export. Local Rust 1.90.0 was used for research. No corpus, generated alternative stream or large transient build cache is needed in Git. Place the pinned 11,854,933-byte file at root corpora/wikidata.bz2. Run from the research directory.

    mkdir -p ../../target/floor
    echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  ../../corpora/wikidata.bz2' | sha256sum -c -

The following checks need only the committed tables. They do not exercise a physical host.

    python3 -B unamb.py | diff -u unamb.txt -
    python3 -B gaporder.py | diff -u gaporder.txt -
    python3 -B uncross.py | diff -u uncross.txt -
    python3 -B probeproof.py | diff -u probeproof.txt -
    python3 -B viewproof.py | diff -u viewproof.txt -

To repeat the actual checks, the first group covers the threshold and partition arguments. The second replays the stored switches against the pin, with the Rust exporter supplying a reference for the canonical wire. The final group exercises the trajectory and page prototypes locally. The slow search that found the witnesses is optional. Its settings are in [separation.md](separation.md) and [observations.md](observations.md).

    ./unambtest.sh && ./lchange.sh && ./adjacent.sh && ./mountain.sh && ./gaptest.sh
    ./unamb.sh && ./payload.sh gaporder
    ./uncrosstest.sh && ./payload.sh uncross

    ./build.sh writeprice
    ../../target/writeprice ../../corpora/wikidata.bz2 ../../target/floor/first.pack
    head -1 writeprice.log | sha256sum -c -
    ./probeproof.sh 3 && python3 -B probeproof.py
    ./viewproof.sh && python3 -B viewproof.py

    ./entrant.sh && python3 -B entrant.py
    ./growing.sh && python3 -B growing.py
    ./yielding.sh && python3 -B yielding.py

## Exact resumption point

The finished CR a argument deliberately drops interactions between bisections. No exact optimum or cost for communicating additional choices was established. The most promising next question is **how many independent ordering decisions must be supplied to escape the closed-partition bound, and can an observation already made during entropy decoding carry one such decision directly into a placement or release?** A candidate starting point is to relate the rank of the crossing matrix on disjoint free gaps to the number of remaining full-lap choices, then price how far one acquired answer can propagate. This proposal has not been tested. It must distinguish raw alternatives from those still valid under actual widths, expansion and CRC, and allow choices made during emission. A fixed packet that already contains those choices can hide the difficult part.

The latest shared mathematical checkpoint before the pause was [the crossings note](https://github.com/lmmx/mibz2/blob/9bdfad7003aeb0de52a0bb1b7947f680c92efcf0/docs/journal/2026-12-08-exchange/interventions/2026-12-13-0037-inverse-crossings.md). On resumption read subsequent journal developments first. No acknowledgment, synchronous turn, scheduled continuation or participant restart is needed.
