# T116 stage 2 pinned Rust screen

Resume #3010, existing investigation `decoder-composition--t116-pinned-rust-screen`.
The initial prerequisite STOP remains in its delta; the documented #2989 user-local
Debian Valgrind extraction resolves it. No system installation.

Frozen before new data: unchanged journal gate, stock K4 versus forced-unroll K8,
A=16, M2 plain, K16 forced-unroll separate control. Byte and CRC parity required;
K8 walk Ir / K4 walk Ir <=1.05 prepares stage 3, never authorizes adoption.
Budget: one build per arm, one w00 smoke and one full walk/whole-run profile each;
repair setup failures only. No tuning, extra anchors, trace prepass, T113 or i9 run.
Source pin 5e7ef854 (src/Cargo files identical to journal's 3ca987fc2).
Original tie_driver and lane patches are unchanged. Separate existing #2989
verification driver checks every output byte and CRC against Plain outside profiling.
Root release profile: opt-level 3, fat LTO, codegen-units 1, line-tables-only debug,
default features and default x86_64 target CPU, RUSTFLAGS unset, Rust 1.99.1.
Instruction addresses are retained for stack attribution; simulation geometry and
collection boundaries match the original screen. Whole-run includes input reading,
block parsing, construction, walk, stitching, slab work, RLE1/CRC and teardown.
