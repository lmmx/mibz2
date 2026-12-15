# Physical check of direct LF emission

The [eight-reader VM screen](READERS.md) passed. Request one cooperative
transfer comparison after independent safety and queue-fitness review.
The question is whether eliminating the column buys time over both close
rivals on the 10900K. Nothing here changes a production route.

## Readers and work

Stage four isolated crates from the ready checkout under target. Include
all of the unmodified release harness, dependencies, features and profile.
Check the whole staged source digest of each role against the corresponding
VM reader before compiling. See [the manifest](locked.sources).
The JSON roles bind the decoder base and the complete implementation.
Use the exact candidate and verify its carry to the ready pin. Decline a
changed source, unreviewed pin or different registration.

| Role | What each process does |
|---|---|
| stock | Unmodified 0.5.30 streaming reader at a206616f69a716ac055a99a61214fd660d80010a |
| dated16 | Chronological byte MTF, then two-byte LF construction and inversion |
| group-lf | Grouped byte MTF, then the checked distance walk on ordinary 32-bit LF |
| fused | Grouped chronological MTF with advancing two-byte LF codes as its payload |

The external command maps every arm to its own unmodified ab child mibz2.
Construction of the reader and its scratch space, scan, MTF, inverse,
RLE1, block and stream CRC, delivery, hash and completion are all timed.
Record wall, CPU, last byte and peak RSS. Each row must deliver the correct
length and streaming hash. The timed process always starts fresh. The
shell's source checks, build, input generation, file hashing and row check
lie outside the child timer in all arms. A new process keeps the shell's
build CPU and RSS out of the measurement.

Use the standard Wikidata file and the three exact ab gen 16 inputs from
the VM screen. The .ab16 files name and pin the generated compressed
streams. Verify all four input digests, then full delivered SHA-256,
length and streaming hash for all four executables at 1, 4 and 10
requested threads against the frozen [references](data/reader/checks.jsonl).
The first warmup pays for building and checking the four roles. No timed
sample is accepted on missing input, shallow-clone generator substitution,
failed parity, changed executable or mismatched source. The wrapper
checks the binary and input on each run, before starting the timed child.
It checks length and hash before reporting success. The cooperative
projection keeps the hash, timing and regime fields. It drops extra
child metadata such as binary digest and output length.

## Machine, budget and decision

Use the i9-10900K with ten cores, all twenty logical CPUs available and
unlimited quota. Unpinned, normal placement, stock window. Use the
60-second settle probe, 2-second busy check and 100 ms prespin. Retain
sysfs state. Four batches, one discarded warmup round in each. Four
global rounds per batch, cyclically shifted and reversed every cycle.
Each arm occupies every position once per batch. There are 16 paired
observations per contrast and cell, 768 retained child runs. Allow 1,200 s
per batch and 4,800 s total, including the cold four-build warmup. One
attempt only. No retry for noise, loss or missing rows.

Before reading the result verify the receipt, final evidence commit,
archive SHA-256 and sidecar, identity, pin and registration. Apply
physical.py to the full final archive. Reject incomplete grids, an
overrun, error, wrong hash or regime drift. Use the shared paired log
ratio estimator in coop_decoder.geo_ci for all contrasts. Keep every
row. Report medians, ratios, 95% intervals, wins, throughput, CPU,
last byte and peak memory. These are development comparisons.

Advance the dense mechanism only if all of the following hold.

* For random and records at one thread, fused/stock wall point at most
  0.85, upper bound below one and CPU point below one, on both.
* Against each of dated16 and group-lf separately, one-thread wall
  points below one on both dense cases and an upper bound below one
  on at least one of them.
* No dense wall lower bound above one against any control at any width.
  Also require dense wall point at most 1.05 against stock at every width.
* No Wikidata or text wall lower bound above one against stock at any
  width. Report the shared primary trade-off assessment separately.
* Hold for review on CPU point above 1.03 with lower bound above one,
  median RSS ratio above 1.10, or maximum candidate peak minus minimum
  stock peak above 64 MiB, anywhere against stock.

A win confined to the dense route cannot qualify a standalone change
under performance rule 1. Keep the primary cells and that limitation
visible in the readback. No default or release authority follows here.

~~~sh
p=research/composition-probes/deferred-lf-origin
pin=$(git rev-parse HEAD)
python3 -B "$p/physical.py" --carry "$pin"
just validate-bench-deferred-lf-origin-i9
# Only after verifying a final receipt
python3 -B "$p/physical.py" "$bundle" "$pin"
~~~
