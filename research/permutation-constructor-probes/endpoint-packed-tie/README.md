# Explicit packed proper ties in Open Narrow

Frozen 2026-12-10 before measurement. Claim: permutation-constructor-golf--endpoint-packed-tie.
Base: cae52bc5cc3cff0d8d35d90b2b90c19ef5249499 (unchanged master).
Prior: PR #2982 at 9c9259e4358d438842986d40ea7f66b99f84111a stopped its half-link replacement under Rust 1.99.1. This distinct mechanism writes each final packed word once, including source-head and predecessor/successor aliases, using the 00:37 journal schedule. No general window, strict splice, Cells change or queue change.

## Frozen local screen

Budget: 100 local minutes, at most two generated-code/profiling builds per arm and one distinct rescue if source/assembly identifies a material lever. Rust 1.99.1, root release settings with debug info for attribution. Baseline and candidate use identical drivers and real 12-window Wikidata input. Require byte/CRC parity, exhaustive and real LF-arrow/word parity, preserved join operands and rule sequence. New code is safe Rust; no unsafe operation is introduced.

Report actual induced constructor instructions, data references and static stack-referencing generated instructions separately. Static instruction inventory is not executed traffic. Pass the exploratory lower-work screen only if constructor instructions decrease and stores do not rise on both repeat builds; otherwise retain a scoped STOP. Elapsed VM numbers, if collected, remain diagnostic. This screen cannot authorize production adoption or i9 queue changes.

All prototype edits occur in disposable source snapshots; production remains byte-identical. Preserve the patch, exact build commands, input hashes, raw counts and limitations. A successful screen leaves the exact candidate for independent scrutiny/adoption under ordinary ownership.

## Attempt 1: tie-first dispatch (08:58 UTC readback)

Completed baseline/candidate profiles: Ir 667,566,002 -> 673,212,533; Dr 123,817,607 -> 113,825,479; Dw 85,217,494 -> 82,129,393. This attempt fails the instruction condition despite fewer data references. Static Narrow instructions 3016 -> 3264; rsp memory-reference instructions 433 -> 442. Wide inventory is unchanged. Both byte/CRC and real Narrow/Wide-tight LF audits pass; identical join/rule fingerprint 83e909c3184cd087.

The one permitted distinct rescue keeps the original `aw <= bw` outer dispatch and nests the packed-tie branch inside it. This targets avoidable instruction/branch organisation in the strict path while retaining exactly the same packed assignments. The frozen instruction/store rule remains unchanged. First-attempt evidence stays immutable. The second profiles additionally retain instruction addresses to price executed rsp references (not inferred from source line zero). No additional build sweep is authorised.

## Final scoped verdict: STOP

Both safe-Rust packed implementations preserve the checked semantics but fail the frozen instruction screen. The one budgeted branch-layout rescue also increases stores. Production `src/`, root Cargo files and the workstation queue remain unchanged. This is a compiler/work-count result, not a measured elapsed slowdown or an impossibility result for packed updates.

| Actual induced constructor event | Master | Tie-first packed | Nested packed |
|---|---:|---:|---:|
| Instructions | 667,566,002 | 673,212,533 (+0.846%) | 674,069,163 (+0.974%) |
| Data reads | 123,817,607 | 113,825,479 (-8.070%) | 118,142,195 (-4.584%) |
| Data writes | 85,217,494 | 82,129,393 (-3.624%) | 86,447,041 (+1.443%) |
| Explicit rsp reads in constructor body | 64,430,248 | 55,429,258 | 59,745,974 |
| Explicit rsp writes in constructor body | 28,926,576 | 27,818,941 | 32,135,657 |

The first two arms' instruction-address passes exactly reproduce their earlier source-line totals; the nested arm stopped after its first profile. All profiles execute the actual root `induced_with<Narrow>` in 233 Open constructions from the 431-block corpus. The driver uses `OpenCells`, the shipped route that selects Open, plus `ForcedOpenCells` for byte checks; this does not measure eager Cells. Full debug information, release optimization/fat LTO/one codegen unit, Rust 1.99.1 and Valgrind 3.24.0 are common to all arms.

`traffic.py` joins self-event addresses to the retained objdump instructions and verifies that all self-event rows sum to the Callgrind summary. Stack rows count explicit `%rsp` memory operands, excluding `lea` and `nop`; they do not infer spills from source line zero. They exclude implicit call/push/pop stack effects, external callees, and memory referenced through other registers. Consequently these are an exact identified subset of generated stack traffic, not all stack accesses or an isolated elimination-phase measurement. Callgrind data-reference conventions are not literal architectural load/store instruction counts. Static Narrow instruction/rsp-reference inventories are 3016/433, 3264/442 and 3262/463; Wide stays 2959/442. Static site counts and dynamic event counts tell different stories: the tie-first arm adds static stack sites while executing fewer stack references.

Both packed schedules reduce the logical tie writes to the journal's 4 adjacent or 7-[source head]-[one-node gap] nonadjacent final words. The generated total does not follow that source ledger: alias branches, bounds checks, branch arrangement and allocation across the constructor also cost work. The nested rescue is distinct but loses more; no further layout sweep is justified within this frozen budget. A future materially different proof-backed lowering or compiler strategy may investigate the surviving traffic saving, but neither tested patch is an adoption candidate under this screen.

## Correctness and exact source scope

All three arms decode 431 blocks / 209,700,196 bytes identically to Plain with both Open routes (FNV1a `7e03818a3b10adaa`, CRC fold `ea01be46014b9a05`). All 431 real columns / 209,706,557 rows pass every retained LF-arrow and spelling check under Narrow and forced Wide/tight. The test-only fingerprint includes each join's x/y, widths, operand handles, resulting handle, rule top and last rule words; it is `83e909c3184cd087` in all three arms. The original join remains before all link edits; no width, common-tail, strict-operation, rule-allocation or spiral semantics change.

The first packed arm passes the full Open suite: 52 tests, including 26,135 exhaustive column/mark/threshold triples with six arrow audits each, with two ignored tests (the scratch search and separately executed real audit). It also passes the two guard-corpus tests and 14 malformed/CRC/truncation decoder tests. The nested arm reuses the identical packed method and passes its own complete real Narrow/Wide audit and byte checks. No unsafe Rust is added or changed. These are prototype checks, not a new production B5/adoption approval.

## Reproduction and limitations

Run `build.py base`, `build.py candidate`, `build.py nested` from a fresh checkout with Rust 1.99.1 on PATH. They make fresh `target/endpoint-packed-tie/<arm>` snapshots of the fixed master pin, import the identical retained driver/audit and emit exact patches. Verify every window against `results/inputs.json` / `bench/wikidata.json`; the source is `origin/bench-data`, `windows/wikidata-20261019/`.

For each release executable, run `VERIFY_PLAIN=1 <exe> 1 windows/wikidata-20261019/*.bin`. Set `DUMP_COLUMNS=target/endpoint-packed-tie/columns.bin` on one run. Run `audit.py <arm>` after building the profiling executable, then `MIBZ2_TIE_COLUMNS=<absolute columns path> cargo test --locked --release --lib --manifest-path target/endpoint-packed-tie/<arm>/Cargo.toml endpoint_direct_tie_wikidata_arrows -- --ignored --nocapture`. Test-only fingerprints do not enter the preserved profiling executable.

Profile with `valgrind --tool=callgrind --cache-sim=yes --dump-instr=yes --read-inline-info=yes --collect-atstart=no --toggle-collect='*induced_with*' --callgrind-out-file=<arm>-instr.callgrind <exe> 1 windows/wikidata-20261019/*.bin`. The non-instruction profiles omit `--dump-instr=yes`. Generate `target/endpoint-packed-tie/<arm>.asm` using `objdump -Cd <exe>`, then run `assembly.py <arm>` and `traffic.py`. `results/manifest.json` pins compiler and binary/patch hashes. `parse_callgrind.py` handles the source-line profiles; `traffic.py` handles the instruction-address profiles.

The host's simulated cache geometry and brk-segment warning are retained in raw logs; every profile completed with the expected CRC. Driver elapsed numbers occurred amid other local work and are not paired timing evidence. Missing system Valgrind was resolved by extracting Debian `valgrind_3.24.0-3_amd64.deb` beneath the disposable target directory; no system package or workstation queue change was made. No target-machine performance claim is made.

Raw logs and Callgrind profiles are gzip-compressed byte-for-byte. Both parsers accept the retained compressed files; compression changes no events or evidence.
