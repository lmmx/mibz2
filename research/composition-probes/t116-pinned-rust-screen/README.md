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

## Final receipt: PASS (instruction screen only)

The documented user-local route worked. Valgrind 3.24.0, Rust 1.99.1
(58cf8f9c35b355199727627d07ae34a4e2846d67; LLVM 23.1.1), all twelve
manifest-matched raw windows. w00 smoke: 37 blocks, 19,800,013 bytes,
CRC fold 206615f7ad1f4c5b, 70,238,810 walk Ir. Every full arm passed
byte-for-byte Open and ForcedOpen versus Plain checks on 431 parsed blocks /
209,700,196 bytes; FNV1a 7e03818a3b10adaa, CRC fold ea01be46014b9a05.
All six profile processes completed with that same byte count and CRC fold.

| Arm, A=16 | Walk Ir, including callees | Change | Whole-run Ir | Change |
|---|---:|---:|---:|---:|
| Stock K4 | 843,205,123 | — | 3,519,800,997 | — |
| Forced-unroll K8 | 878,636,552 | +4.202% | 3,555,496,119 | +1.014% |
| Forced-unroll K16 control | 875,811,812 | +3.867% | 3,553,017,792 | +0.944% |

K8/K4 walk ratio 1.0420199404 passes the frozen <=1.05 gate. This reproduces
increased instruction cost on the actual Rust pin, not an elapsed speedup.
K8 adds 35,431,429 walk Ir and 35,695,122 whole-run Ir; 263,693 added Ir lie
outside the collected walk. K16 is a separate control, not a replacement winner.

### Paid work and stack traffic

| Self-cost or identified traffic | K4 | K8 | K16 |
|---|---:|---:|---:|
| Walk libc memcpy/memmove Ir | 56,674,514 | 56,673,511 | 56,673,948 |
| Walk `spill_word` self Ir | 8,178,906 | 8,178,906 | 8,178,906 |
| Walk `flush_full_chunk` self Ir | 2,023,948 | 2,023,948 | 2,023,948 |
| Whole-run libc memcpy/memmove Ir | 111,030,152 | 111,084,151 | 111,115,942 |
| Whole-run libc memset Ir | 184,613,165 | 184,626,391 | 184,660,998 |
| Walk explicit rsp data reads | 168,442,601 | 205,533,600 | 207,384,247 |
| Walk explicit rsp data writes | 46,647,602 | 62,102,719 | 67,920,045 |

Slab flushes and spills are included in walk-plus-callees; post-walk tail stitching,
slab allocation/initialisation and other decoder work are included in whole-run.
The libc whole-run rows include copies/clears elsewhere too; they are not isolated
stitching estimates. `spill_word` is a decoder routine, not a compiler-spill label.
The rsp rows are executed explicit `%rsp` memory operands in the profiling binary,
excluding lea/nop, implicit stack operations, callees in other objects and references
through other registers. They quantify an identified stack-traffic subset, not an
exact isolated compiler-spill count. Callgrind Dr/Dw are data-reference events.
`summarize.py` retains every function's self events and checks their sum against
Callgrind's footer totals; each whole-run header summary contains two additional
unattributed Ir, explicitly retained in `summary_minus_attributed`. Gate and table
use header summaries. Walk summaries and attributed totals match exactly.

The unsymbolized libc offsets 0x162880 and 0x163280 were independently resolved as
memcpy/memmove and memset under Valgrind using `resolve_libc.c`; native IFUNC
resolution differs, so native offsets are not used for attribution. Raw logs retain
Valgrind's brk-overflow warning; all runs nevertheless completed. The cache headers
confirm 32 KiB/8-way/64-byte D1 and 256 KiB/4-way/64-byte LL despite the startup
host-cache warning. No physical miss count or shared-host timing claim is made.

### Reproduction and next dependency

From this checkout, extract the package without a system install:

```sh
mkdir -p target/t116-tools
curl -fL https://deb.debian.org/debian/pool/main/v/valgrind/valgrind_3.24.0-3_amd64.deb -o target/t116-tools/valgrind.deb
dpkg-deb -x target/t116-tools/valgrind.deb target/t116-tools/valgrind
python3 research/composition-probes/t116-pinned-rust-screen/run.py build k4
python3 research/composition-probes/t116-pinned-rust-screen/run.py profile k4 walk smoke
```

Repeat `build` for k8/k16 and `profile ARM walk`, `profile ARM whole` for each arm.
Use fresh snapshot directories; never overwrite a prior attempt. `run.py` selects
the existing workspace toolchain homes; adapt only those home paths on another host.
It changes no source outside disposable snapshots. `manifest.py` verifies inputs and
pins the package, compiler, host, original driver, lane sources and both binaries.
Raw profiles and assembly are gzip-preserved; `summarize.py` reads them directly.

Next dependency is the frozen stage-3 i9 handoff: interleaved K4/K8/K16 timings at
A=16, separate walk and whole-block times, fit exposed cost from 4->8, and collect
pending-miss/stall counters before interpreting 8->16. Use the exact source/patch
and toolchain pins here with recorded target build flags. This screen creates no
queue entry, ready tag, new claim, production adoption or hardware run.
