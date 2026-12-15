# Bounded growth for the contiguous vector

The speculative vector at the reviewed i9 pin can abort on valid low-ratio
streams under resource limits. The address-space probes in this directory
document the failure. This separate branch tests a portable, safe-Rust
recovery strategy. There is no change to #3430 or to its registered attempt.
Never set a ready tag to this branch.

## Algorithm

The first request is at most the shipped `max(4 × input, 1 MiB)`, the
speculation cap and one 32 MiB step. Each request uses
`Vec::try_reserve_exact` before any initialisation. A failed request
refuses the entire attempt. The output vector, speculative state and
worker scratch drop before recovery calls the shipped decoder.

The scheduler pauses before taking any block whose known length exceeds
the remaining destination. Already issued jobs finish, every scoped
worker joins and the unassigned tail is detached from the scheduler.
Unassigned plans, pending buffers, the completed prefix and per-worker
scratch survive this boundary. The next epoch receives a fresh borrow
beginning exactly after the assigned prefix. Each block is planned once
and placed once on a successful call. No worker reference to the vector
can cross a growth operation.

Let `p` be the assigned prefix and `n` the complete next block length.
When `p + n` would exceed the cap the attempt refuses. Otherwise the next
request is at most `p + max(n, min(step, p + n))`. It fits the complete
waiting block, exceeds the previous limit and is at most `2 × (p + n)`.
Thus on successful decoding the largest request is bounded by the greater
of the shipped first reservation and twice the decoded length. The
original 1 GiB, input and block-count ceilings still apply. This bounds
destination requests. An allocator may round up, and workspace and thread
memory remain additional.

## Costs and limitations

A safe, fallible vector allocates uninitialised capacity and subsequently
zeroes the new extent with `resize`. First touch and zero fill can run on
the caller. Each epoch joins and restarts threads. A growing allocation
may also move and copy earlier output. At most one 32 MiB step or the
currently waiting block is initialised ahead of the prefix. This bounds
the added writes without making them free. A production move to spare
capacity would need a separate initialisation proof, independent safety
review and a complete new measurement. Scratch allocations and the
fallback retain the shipped allocation-failure behaviour.

## Verification

From this branch's root, build and run

```sh
D=research/composition-probes/pool-contiguous-output
cargo test --release --locked --features pooled-division --lib pooled_contiguous_tests
cargo build --release --locked --features pooled-division --lib
rustc --edition 2021 -O --extern mibz2=target/release/deps/libmibz2.rlib \
    -L dependency=target/release/deps "$D/diagnostics/pressure.rs" -o target/pressure
python3 "$D/diagnostics/pressure.py" target/pressure
```

The driver now adds a third arm. A 48 MiB speculative limit forces a
refusal after the first 32 MiB epoch and a full retry through the public
decoder. Both that fallback and the direct arm must produce the exact
expected digest on every constrained input. The unit tests inject a real
`TryReserveError` after an already verified prefix and exercise boundaries
smaller than one block, multiple worker counts and late CRC failure.

## Local verdict, 15 December

The release build at `5805a5adeb846e8c2e4491e14c98ab56b10e9d9c`
passed all eleven direct-path tests twice, including the failed
reservation and late corruption. Clippy passed with warnings denied.
The 69 MiB no-op code-length test preserved `BlockTooLarge` at block
zero, bit 32.

All nine constrained cases passed with matching SHA-256. On each of
the three inputs the unrestricted speculative arm returned the direct
result, while the 48 MiB arm returned the production fallback. All seven
corpora also matched the production bytes and intact destination guards.
See [pressure](pressure-epochs.txt) and [parity](parity-epochs.txt).

This removes the earlier output-allocation abort on these inputs. It
does not establish performance on the i9, global recovery from allocator
failure or production approval. Only the original reviewed development
screen is registered.

## Local cost check before timing

Use the original registration's interleaved four-thread VM diagnostic
on the fallible variant at `5805a5adeb846e8c2e4491e14c98ab56b10e9d9c`.
Build one release `ab` binary with `pooled-division`. Run
`diagnostics/pilot.py` at the repository root with the same checked
Wikidata and text inputs. Four paired rounds per input in fresh processes,
order AB, BA, BA, AB, A the public control. Verify every hash and length.
Keep the raw rows and report API, wall, CPU and RSS separately.

If the fallible arm uses more process CPU than control on at least three
of four Wikidata pairs, prioritise the extra zero fill and startup costs
in the next design. Otherwise retain it as a viable safety reference.
Text remains a guard for any future adoption. These shared-VM timings
cannot extend the frozen i9 screen to this variant or settle its speed.

## Local cost readback, 15 December

The executable built from `f5ace8809da8e602d9f34326be2da23fbed4a62a`
with `cargo build --release --locked --features pooled-division --example ab`
had SHA-256
`c1a614ee9d4247ae297afa35b963cc8eeb3012221f47934e2385f23ea1d89204`.
The implementation and harness match `5805a5ade` exactly. All sixteen
fresh-process samples passed their byte-count and hash checks.
See [raw VM rows](vm-epochs.jsonl).

| Input | Arm | Median API ms | Median wall ms | Median CPU ms | Median peak KiB |
|---|---|---:|---:|---:|---:|
| Wikidata | Public control | 2749.10 | 2981.80 | 2951.70 | 294416 |
| Wikidata | Fallible epochs | 2170.83 | 2674.40 | 2012.30 | 267124 |
| Text | Public control | 174.83 | 179.10 | 193.55 | 42156 |
| Text | Fallible epochs | 307.21 | 313.50 | 223.45 | 47412 |

Wikidata process CPU ratios were 0.613, 0.441, 0.633 and 0.823. Keep
the implementation as a viable safety reference under the predeclared
rule. Elapsed API ratios were 1.272, 0.660, 1.014 and 0.687. Summed
run-queue time reached 10.856 seconds. This VM cannot settle throughput.

Text again lost on API time in three of four pairs, with CPU higher in
three and RSS higher in all four. Its eight blocks make a good test of
startup, tail imbalance and the fixed cost of scanning before decoding.
Check both registered text sizes when the physical bundle returns.
The 4T diagnostics do not select a dispatch threshold.
