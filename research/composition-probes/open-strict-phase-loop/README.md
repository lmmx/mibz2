# Separate strict-phase loop in production Open

**STOP on the pinned generated-work screen.** The minimal separate loop saves 6.40% of writes but adds 5.79% of constructor instructions. Mirroring its entry gates reduces that overhead to 2.24%. Fixed-winner joins, priced separately on the minimal loop, save only 0.0452% of instructions and add 3.16% of writes. All tested implementations preserve exact bytes, LF arrows, handles and births. No production source, root build file or i9 queue entry changed; no i9 run was requested. This is a work-count result, not an elapsed performance verdict.

[registration.md](registration.md) freezes the finite comparison and its one entry-dispatch repair. The baseline is unchanged master `58992a30071d5aa6b70c1efeaa6f23e150aa5a69`, with Rust 1.99.1, release/fat LTO, one codegen unit and debug information level 2. The baseline reproduces #2989's 667,566,002 instructions exactly. This implements the 09:04 journal's separate strict loop and the newer checked pre-commit/room schedule, drawing on #2988's positive logical-store census. It does not reuse the stopped tie rewrite.

## Price, including the separate callees

Callgrind 3.24.0 collects the actual Open constructor, its strict functions and other called work over all 12 pinned Wikidata windows: 431 complete blocks, 233 Open Narrow constructions. `traffic.py` checks that all self-event rows sum to the raw profile summary. `function_costs.py` reports caller and callee costs separately, without dropping the new functions from the total.

| Arm | Instructions | Data reads | Data writes | Instructions vs control |
|---|---:|---:|---:|---:|
| Unchanged control | 667,566,002 | 123,817,607 | 85,217,494 | — |
| Minimal range loop, ordinary joins | 706,206,580 | 129,894,943 | 79,761,579 | +5.788% |
| Same loop, mirrored entry gates | 682,529,428 | 127,862,627 | 81,857,998 | +2.241% |
| Minimal loop, prepared winner | 705,887,358 | 131,513,989 | 82,284,385 | +5.740% |

The repair changes only the entry source from a runtime five-value tuple to mirrored direction gates. The two strict callees have identical self events in minimal and mirrored: 134,287,719 instructions combined. Caller instructions fall from 558,520,750 to 534,845,229. This identifies the changed caller as the location of the saving; it does not distinguish individual entry instructions from the compiler's changed allocation/branch layout. All original scalar source lines remain identical, verified by `source_check.py`; that is not machine-code identity of the caller.

The prepared-winner arm is measured against **minimal**, not the repaired arm: 319,222 fewer instructions (-0.0452%), 1,619,046 more reads (+1.246%), and 2,522,806 more writes (+3.163%). Its caller self events equal minimal's. The saving is only 0.238% of strict-callee instructions. Combining it with the mirrored gate was not measured and no additive speed claim follows.

| Executed explicit rsp operands | Control | Minimal | Mirrored | Prepared winner |
|---|---:|---:|---:|---:|
| Reads | 64,430,288 | 69,667,472 | 67,635,165 | 73,101,979 |
| Writes | 28,926,576 | 26,150,161 | 28,247,512 | 28,948,551 |

These join instruction addresses to disassembly for the executable's collected self events, including the new callees. They exclude implicit push/pop/call traffic, external objects, and accesses through other registers. They are a measured subset, not a complete spill count. Unlike #2989's constructor-body subset, this full-executable match includes 40 additional baseline reads. Preparing the winner adds 3,434,507 such reads and 2,798,390 writes against minimal. Both minimal strict functions have six register saves and an 88-byte stack allocation; static frame size alone is not an executed-traffic measure.

## Implementation and exactness

`build.py` creates fresh disposable snapshots. The `.patch` files are the complete profiling edits against the fixed baseline. The generic scalar branches, ordinary join, Wide and spiral implementations are unchanged. Only Narrow `eliminate::<false>` can enter the separate `#[inline(never)]` function, before the first of two distinct strict cuts. The guard requires positive loser widths and sufficient room for `W-1` ordinary births. On a miss, the original scalar path retains its growth sequence.

Within a phase the winner width stays in a register; every losing handle and four-word rule is published immediately, in scalar order. The original active links remain readable until commit. At a partial exit the order `w r ... p f ... l 0` becomes `w f ... l r ... p 0`, with the `p=r` alias combined. The admitted range has at least two losers, so `f=l` cannot occur. At a full turn `p=w`, the original list order is already final and no link is stored. The winner width, consumed rows and cut count are published before returning to the original completion-before-room guard. The whole-phase room certificate prevents an internal growth return; no early arena growth is introduced.

The optional join prepares the fixed handle, raw ID and exact length once. A lazy `Option<u128>` distinguishes an uncached payload from a zero-byte literal. Every variable handle, birth, short/long decision, true long length, child ID, rule cursor and returned saturated tag follows scalar order. No deduplication, powering or changed birth policy is used.

All four arms pass full bytes and CRC parity against Plain under both Open routes: **431 blocks / 209,700,196 decoded bytes**, FNV1a `7e03818a3b10adaa`, CRC fold `ea01be46014b9a05`. All four real audits inspect **431 columns / 209,706,557 rows** in Narrow and forced Wide/tight, with every retained LF arrow and word exact. The audit-only fingerprint hashes both join operands, the returned handle, cursor and every emitted rule word; all arms give **`2b6ebb0987026251`**. This includes empty joins, not only allocated records.

Control/minimal/mirrored each pass 52 Open tests; hoisted passes 53, including 486 direct scalar/prepared comparisons over empty/zero-byte operands and 14/15/16/1022/1023/1024 spelling boundaries, with repeated payload-cache reuse. Minimal and hoisted additionally pass the 2 corpus guards and 14 decoder tests covering malformed tables, selectors, CRC, truncation and shape boundaries. Expected poison-control panics in the Open logs are caught by their tests. Archived packed-schedule and curried-join model outputs reproduce byte for byte. Test instrumentation is absent from the profiling binaries.

The mirrored and prepared real LF audits each observe 261,351 admitted entries, 1,284,851 strict cuts (maximum 291), 151,405 tie exits and 109,946 reversals; no admitted full turn. The separate mirrored room census records **773 evaluated certificate misses**, preserving fallback. These are **audit-path** counts, not a replacement for #2988's shipped-route census: the audit directly constructs each column and forces a second Wide/tight pass. Existing exhaustive/spiral/tight tests cover boundaries absent from this real corpus.

All added code uses safe indexing and safe Rust. `source_check.py` verifies no unsafe addition and exact preservation of the original scalar text. B5's new/changed-unsafe trigger is absent; no independent B5 approval or Miri pass is claimed. Future production or paired-i9 candidates still need their ordinary safety, LF-arrow, registration and target-machine gates.

## Interpretation and bounded next action

The strict geometry saving survives as fewer generated writes, but these lowerings pay more total work. The separate call boundary does not prevent caller allocation changes, and the prepared winner's longer live state consumes its tiny instruction benefit. This is a scoped STOP on these three patches, not an impossibility theorem for strict phases or the curried join operation. No further variant or threshold sweep belongs to this completed registration. A materially different phase state/call interface, or a preparation split that keeps short-payload state out of long-only phases, would need a new bounded question and paid comparison. There is no qualified i9 candidate here.

## Reproduction

Input hashes are in `results/inputs.json`, originating in `bench/wikidata.json`; obtain `w00.bin` through `w11.bin` from `bench-data/windows/wikidata-20261019/`. Copied driver/checks and the original stack parser come from #2989 at `262f21553921effb21d35dbdb450d55c0d718f5e`. This study changes only its own copy.

With Rust 1.99.1 on PATH, run `python3 research/composition-probes/open-strict-phase-loop/build.py ARM` for `base`, `minimal`, `mirrored`, `hoisted`. It refuses an existing snapshot directory. The profiling example is `target/open-strict-phase-loop/ARM/target/release/examples/endpoint_direct_tie`. Run `VERIFY_PLAIN=1 EXE 1 WINDOWS/*.bin`; add `DUMP_COLUMNS=ABSOLUTE_FILE` once for the arrow audit. Profile using `--tool=callgrind --cache-sim=yes --dump-instr=yes --read-inline-info=yes --collect-atstart=no --toggle-collect='*induced_with*'`. Preserve full `objdump -Cd EXE` output before audit instrumentation.

Then `audit.py ARM` instruments only the test snapshot. Run `cargo test --locked --release --manifest-path SNAPSHOT/Cargo.toml --lib open::`, followed by `MIBZ2_TIE_COLUMNS=ABSOLUTE_FILE cargo test --locked --release --manifest-path SNAPSHOT/Cargo.toml --lib endpoint_direct_tie_wikidata_arrows -- --ignored --nocapture`. `census.py mirrored` adds the room counter to an already audited snapshot. `traffic.py`, `function_costs.py`, `summarize.py` and `source_check.py` reproduce retained readbacks. Compiler, binary and patch pins, raw profiles, full compressed disassembly and checks are under `results/` with a final digest manifest. Local elapsed fields occurred amid parallel builds/profiles and are not paired timing evidence. Valgrind's simulated cache/brk warnings are preserved; every profile completed with the expected CRC.

## Evidence integration

Independently integrated #2988 at exact head `1f815479b7f3ddd48542f2028de695043a82b9f7` (merge `58992a30071d5aa6b70c1efeaa6f23e150aa5a69`) after summary reproduction and all 12 manifest checks, and #2989 at `262f21553921effb21d35dbdb450d55c0d718f5e` (merge `25fc9cc836bc161f1e0b6cbdb12d12374c721138`) after traffic-summary reproduction. Both had green exact-head checks; both holds were released. Neither earlier experiment was rerun. The clone preflight mistake is recorded in `incidents.md` and `swarm/incidents:2026-12-10T094700Z-3d5add.md`.
