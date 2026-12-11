# T116 stage 2: STOP — Callgrind unavailable

claim: decoder-composition--t116-pinned-rust-screen
by: codex
outcome: blocked
evidence: master 5e7ef854e5ee867ba528fe1b2de62c2e80cdb54b; specifications 760235c9a and 5e7ef854e

**Comparison:** shipped Open stock K=4 versus forced-unroll K=8, both A=16; forced-unroll K=16 remains a separate control. M2 plain, no skipping or trace prepass.
**Gate:** proceed to stage 3 only if K=8 walk Ir / stock K=4 walk Ir <= 1.05 with byte and CRC parity. No data were collected and the gate is unchanged.
**Exact blocker:** `valgrind` and `callgrind_annotate` are absent from PATH, /usr/bin and /usr/local/bin. This non-root environment also lacks `sudo` and executable `/usr/local/bin/cloud-agent-packages`; the documented system-package installation route is unavailable. No project-supported user-level Callgrind installation was found.
**Toolchain:** rustc 1.99.1 (58cf8f9c35b355199727627d07ae34a4e2846d67, 2026-10-13), x86_64-unknown-linux-gnu, LLVM 23.1.1. Verified with rustc +1.99.1 -vV after rustup installed the pin.
**Build flags:** none executed; no comparison binary built. Do not infer flags from the earlier Rust 1.97 receipt. Resume must record actual cargo profile/features/RUSTFLAGS and target CPU.
**Measured result:** byte parity, CRC parity, walk Ir, whole-run Ir, spills, stitching and slab costs are all NOT MEASURED. Historical Rust 1.97 counts are not results of this screen.
**Input provenance:** recovered 12 raw windows from origin/bench-data a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a, each 1,048,576 bytes; all SHA-256 values below match bench/wikidata.json.

- w00: b03bd32b1e03616c73c10e12981a500ec4829f46b1040a48dcd4a55cb1cc7024
- w01: 95dcf0d34f4b3b6628ed317419044b2d0580d08b793bd221b240dbc3e5d39959
- w02: 12ca228c2a71e0f9fcf29d81200d1f0bbf1ba287671bd32efec1a071e920844b
- w03: 7361eb56a2ef6c2001259c0fe20848e67b493ee57666135532fb2f1983f2b0d1
- w04: 7572e53733dd527e8dfa3cf9a46018b85467ece687993fa994b0c816eb04c70c
- w05: 755e945cf03a5f6e50408138a1ad30b8a024eec46759796bb5342c2553235a3d
- w06: 78cca9c646e6a06e7fd87397e52034eb1b3183ca646a27daa90a029c075e7572
- w07: e002e96ed72d7a852c181989e48c521fedf9c5f7996a85345e1693f99d5a1036
- w08: 1ecf51cb1915291e1566bf18868ce63362a206ef7d9418d8dc5d992bd51914c4
- w09: acb9b6853f182c2f09240929a6005b54af053743a5b05eaa041abf3940e55eb3
- w10: 0a728b3c2869ca9a718b3ae478dcf325791087b1b76b25e0f53ddd958d01ea6a
- w11: 64072577a130372aa47a7528126ea9757ecdee5ffa0ae733f9206cb2fdc6c724

**Ownership:** fresh brief, live run records and atomic investigation acquisition found no duplicate executable comparison; prior T116 mathematical handoffs do not execute this screen.
**Next dependency:** provide a usable Valgrind/Callgrind runtime, reacquire this investigation, build the three pinned Rust arms and record byte/CRC parity plus separate walk and whole-run counts including all paid costs. The existing walk collection is `--toggle-collect='*Walk*run*'` with callees; whole-run omits it. Cache settings: `--cache-sim=yes --D1=32768,8,64 --LL=262144,4,64`. A pass only prepares the i9 handoff.
**Scope:** prerequisite STOP, not a negative performance result. No i9 run, extra-anchor reopening, T113 reopening, Rust 1.97 substitution or C++ replay.
**Incidents:** none; missing runtime is the task blocker.

**Resume, same #3010:** owner supplied #2989's documented Debian extraction route; it works without system installation. The prerequisite STOP above is historical, not a performance verdict.
**Final receipt: PASS.** Rust 1.99.1 / Callgrind 3.24.0: K4/K8/K16 walk Ir 843,205,123 / 878,636,552 / 875,811,812; whole-run Ir 3,519,800,997 / 3,555,496,119 / 3,553,017,792. K8 walk +4.202% passes <=5%; whole-run +1.014%.
**Parity and evidence:** all three arms match Plain byte-for-byte and CRC on 431 blocks / 209,700,196 bytes; w00 smoke passes. Exact inputs, compiler, flags, binary hashes, raw profiles and paid-work/stack ledger: `research/composition-probes/t116-pinned-rust-screen/README.md` and `results/`.
**Next dependency:** stage-3 i9 handoff with fixed A=16 and separate K16 control, interleaved walk/whole-block timing and pending-miss/stall counters. No queue, hardware run, new claim, extra anchors or T113 change.
