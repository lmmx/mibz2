# Recovery status

The immutable reference is commit `39bc105bb927e1b77f5f3afe54dcfa71df0b08bb`. It is a parent of the first recovery snapshot. The direct worker planner and writer in this directory adapt its bounded version. Keep the registered #3430 attempt and original safety history intact. This is a new research variant. The archived files do not change the decoder in the archive worktree.

[The new i9 evidence and optional worker-count draft](TRANSFER.md) cover the text ×8 regression on the first version. The default staging commands below leave that optional change off.

## Checks completed

* The reference had passed the previous 12 release tests, seven corpus comparisons and nine pressure checks. The first reviewed physical variant is older. It has the recorded constrained-memory abort.
* The [deterministic checks](../evidence/replay-x4.json) include an independent model of the new writer using the real streams, per-block RLE1 positions, CRCs and disjoint output order. The ×4 replay completed 26 epochs, 1,724 blocks and 838,800,784 output bytes. The ab fold was `0bb184f44d120804` and SHA-256 was `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`. The final reservation end was 866,055,216. This is a check on offsets and byte logic. It cannot establish the behavior of Rust's allocator, threads or unsafe code.
* The exact adapter patch reconstructed the intended reference file, the staged code hashes are recorded in `../patches.json`, and `../SHA256SUMS` covers the module and tests. No shell compilation of the new overlay has succeeded or been claimed. The machine exhausted process slots before compilation.

## Fresh-environment checks

Use a full clone with the Rust toolchain, Miri and libbzip2. After extracting the recovery folder into `$d`, run from the repository root. Use the fresh `$tmp` from the top-level instructions and keep both directories outside the repository.

```sh
python3 "$d/spare/schedule.py"
python3 "$d/spare/stage.py" "$tmp/reference" --reference
python3 "$d/spare/stage.py" "$tmp/variant"
(
  cd "$tmp/variant"
  cargo test --release --locked --features pooled-division --lib pooled
  cargo +nightly miri test --features pooled-division --lib pooled_spare
  cargo build --release --locked --features pooled-division --lib
)
```

Extract the reference pressure files from Git since staging only exports build inputs. Run the commands from the reference's `diagnostics/epochs.md`, including both limited and unlimited paths and every level. Keep a local variant of the pressure driver only in the disposable tree.

```sh
git archive 39bc105bb927e1b77f5f3afe54dcfa71df0b08bb research/composition-probes/pool-contiguous-output/diagnostics > "$tmp/probes.tar"
tar -xf "$tmp/probes.tar" -C "$tmp/variant"
(
  cd "$tmp/variant"
  probe=research/composition-probes/pool-contiguous-output/diagnostics
  rustc --edition 2021 -O --extern mibz2=target/release/deps/libmibz2.rlib \
    -L dependency=target/release/deps "$probe/pressure.rs" -o target/pressure
  python3 "$probe/pressure.py" target/pressure
)
```

Exercise the caller-owned output slice and the growing writer, corruption and cancellation after earlier successful epochs, forced refusal during a later growth, extreme run expansion and overlong item behavior, short writes, panics, mixed epochs and guards. Audit both fresh-slice reads and length extension. Do not relax `forbid(unsafe_code)` on the placement consumer. Obtain independent B5 review before using this code as evidence of production readiness.

## Cost of starting workers again

The bounded implementation joins all scoped decoders at every growth. The actual `attempt` implementation accepts a step, so it is possible to test shorter restart schedules without changing the initialization or ownership proof. The deterministic table follows the checked Rust block census, with ten workers including the caller. Launches count nine additional decoder threads per epoch. The discovery stage is separate. The last column is the requested end position in bytes, independent of RSS and materialized length.

| Input | Step MiB | Epochs | Thread launches | Final request |
|---|---:|---:|---:|---:|
| ×1 | 32 | 7 | 63 | 233,354,628 |
| ×1 | 64 | 4 | 36 | 227,309,022 |
| ×1 | 128 | 4 | 36 | 284,518,392 |
| ×1 | 256 | 4 | 36 | 284,518,392 |
| ×4 | 32 | 26 | 234 | 866,055,216 |
| ×4 | 64 | 13 | 117 | 866,309,610 |
| ×4 | 128 | 7 | 63 | 938,818,474 |
| ×4 | 256 | 4 | 36 | 915,536,057 |

For ×4 the 64 MiB step halves restarts with a final reservation only 254,394 bytes larger. At ×1 it removes three epochs and ends with a smaller reservation. The 256 MiB ceiling admits four ×4 epochs with 915,536,057 bytes requested. It also raises the first request and can put pressure on worker allocations. These are deterministic counts with no speedup claim. Preserve 32 MiB as the recovery reference. Test pressure, failures after growth and full paid delivery before selecting a change. The overlay continues using 32 MiB.

[The independent page placement study](https://github.com/lmmx/mibz2/blob/216c36a719420c5d7545059d47fe5df057cfca58/frontier/deltas/2026-12-15-output-page-domains.md) reports an important trap for this exact design. Advice applied to an interior region split a growing allocation on the VM. All three subsequent mremap operations failed with EFAULT and time through consumption rose to 2.84×. Do not add interior page advice to the growing vector on the strength of the VM timings. A future measured comparison should record system time, minor faults and actual page policy. The allocator-only control already matched the custom placement variant there. No i9 effect was established.
