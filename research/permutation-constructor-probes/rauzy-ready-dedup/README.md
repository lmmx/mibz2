# Avoiding repeated g2 readiness work

**Exact executable candidate; general timing verdict unresolved.** Passing the
selected event into its move and deduplicating notifications within each move
reduce work in #2927's actual labelled constructor. Every checked output remains
byte-exact. The five-family paired screen observed lower C+E for dedup in every
round, but text and runs failed the prospectively fixed reference-stability
control. There is no general speedup, i9, production or Wikidata claim.

## What changes

`src/reference.rs` is byte-for-byte #2927's `src/lib.rs` at
`0ca2ebf958c25d2d22cdefc32ad289240b5e8157`. `candidate.rs` differs in two mechanisms:

- `construct::<false>` (`eval`) passes the event already obtained by the readiness
  check into `Geo::step`, removing its second evaluation. No geometry changes
  between selection and execution. It preserves reference steps, paid moves and
  ticks on every exhaustive, deterministic and corpus case.
- `construct::<true>` (`dedup`) additionally keeps a stack-local set of at most
  seven endpoints during `Ready::after`. Each participant/fresh endpoint is
  noted once; a landing-woken corner already noted in the same unchanged geometry
  is skipped. Distinct landing wakes are retained. The array adds 28 stack bytes
  plus its index; there is no domain-sized cache or persistent metadata.

The direct fresh notifications overlap participant endpoints: for an unequal
move, all three fresh rows are among the four participant ends. For an equal
move, the surviving bottom end is also fresh. The set therefore replaces actual
repeated evaluations and queue insertions. It does not merely count a hypothetical
parallel schedule. The landing-wake mechanism from #2914 remains; tests also
check that a paid coincidence stays registered after each processed waiter.

Dedup changes queue multiplicity and can change issue order: 14 of 15 text blocks
and the runs block have changed schedule statistics. The output contract is exact
bytes, not identical schedules. Text loses 141 total paid moves; runs gains 12.
Pattern, random and records keep reference step/payment/tick counts. Do not
attribute the timing difference solely to evaluation count.

Dense endpoints, per-row waiter vectors, initial scheduler population, grammar,
marker transport, and the real emitter are preserved. This does not implement
#2897's sweep and does not change #2926 or #2928's storage mechanisms. Those are
independent composition opportunities. Prior #933 order/emission STOPs remain.

## Correctness and measured scope

Each of reference, eval and dedup passes **79,516** exhaustive all-column,
all-primary cases (binary through length 10, ternary through 7, lanes 1 and 8)
and **168** deterministic guards including periodic and multicycle columns.
All **660** timed outputs on 44 compressed guard blocks and all **45** separate
RSS outputs equal shipped `Plain`. Invalid inputs are rejected as in the reference.
An additional wake-coverage audit passes 2,046 binary columns with a direct corner
order, and post-wake registration assertions pass the full exhaustive/guard suite.
The extra audit was added after timing to examine a possible drain/re-registration
hazard; it passed and changed only test code, not the measured release algorithm.

The screen is frozen at `fcdd5cfda1`, with stability details at `1c266cbac1`, and
executed from `9eb2b551ef`. Build, source, binary and input hashes are retained in
`data/environment.json`. Rust 1.99.1, default target, thin LTO, one codegen unit,
Intel Xeon Platinum 8573C VM, one thread pinned to CPU 1. Independent peers were
active on the host (their timing used CPUs 2 and 3); this was not an exclusive host.
Wikidata was unavailable. The exact five guard inputs are those used by #2927.

Median paired total C+E ratios to the preserved reference:

| family | reference median ms | eval | dedup | reference max/min | stable |
|---|---:|---:|---:|---:|---|
| text | 4566.24 | 1.0114 | 0.8065 | 1.4206 | no |
| runs | 40.51 | 1.0117 | 0.8157 | 1.2595 | no |
| pattern | 876.52 | 1.0175 | 0.5879 | 1.1367 | yes |
| random | 987.87 | 0.8190 | 0.7716 | 1.1414 | yes |
| records | 1151.94 | 0.9461 | 0.7785 | 1.0918 | yes |

The complete frozen verdict for both arms is
`UNRESOLVED_SHARED_VM_STABILITY`. All child CPU/wall ratios exceeded 0.98, but
that did not establish reference stability. No repeat was discarded or rerun.
The stable pattern/random/records cells retain an observed dedup advantage;
they do not repair the failed full-grid control or establish cross-host gains.

Every timed operation pays run discovery, dense maps, ready/heap/waiter work,
set checks, move execution, grammar and marker construction, final-root lookup,
scheduler disposal, real output allocation/emission and product destruction.
Shared input reading, scanner/MTF and independent `Plain` oracle are outside
C+E, equally for all arms; acquisition times are reported in each `.log`.
Exactness comparison happens after the timer. This is the inverse-BWT primitive,
not an end-to-end compressed decoder measurement.

Fresh text processes report peak RSS **81,888 / 81,836 / 89,620 KiB** for
reference/eval/dedup, including identical corpus/oracle retention. Dedup's observed
peak is **9.44% higher**, despite lower terminal allocation capacity (largest text
block: 48,859,022 to 46,479,662 bytes). The capacity statistic is not a peak or a
memory qualification. Grammar capacities match across arms on these guards.
A memory benefit is not established.

## Reuse and reproduce

The candidate is safe Rust and requires no new root dependency. Its small-set
notification routine can be composed with a separately validated sweep or waiter
backend, charging the combined operation afresh. The next useful step is that
concrete composition and a controlled full-cost/memory confirmation, not an
unchanged repeat of this frozen screen. Nothing here qualifies production adoption
or a workstation run.

```sh
cargo test --release --locked --manifest-path research/permutation-constructor-probes/rauzy-ready-dedup/Cargo.toml -- --nocapture
cargo build --release --locked --manifest-path research/permutation-constructor-probes/rauzy-ready-dedup/Cargo.toml
python3 research/permutation-constructor-probes/rauzy-ready-dedup/summarise.py
```

`run.py` records the original five-round comparison and separate RSS child
commands. It refuses to overwrite existing raw files. The published evidence
must remain immutable; a separately authorised reproduction needs a fresh output
location and retains its own environment and pins.
