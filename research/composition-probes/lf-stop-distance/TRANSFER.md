# Physical check of distance-coded LF exits

This is a transfer screen for the checked Segmented decoder in [stop.rs](stop.rs).
The first local reader comparison suggests less time on primary text and less
memory on all Segmented inputs. The text intervals include parity. One-thread
records reversed sign in the separate peak series. Preserve that risk.

## Fixed comparison

Run bench-lf-stop-distance-i9 only after independent exact-head review under
[the lifecycle](../../../bench/cooperative/LIFECYCLE.md). The reference is the
default BzReader at 932299414300129270dc412b9320aa1b31fc213a. Compare to the
same crate with the two successful column sites and the successful Runs site
in Segmented calling the new walk. Keep the normal decoder build, runtime
dispatch and placement. Before any signal check that master still has these
performance inputs. A stronger decoder needs a new comparison.

[transfer.py](transfer.py) stages separate clean archives of the committed
tree beneath target. Both are cargo build --locked --release --example ab
on the pinned compiler, default features, fat LTO, one codegen unit. The
candidate alone links the checked module. Its staged test and trace builds
also apply [ledger.patch](ledger.patch) with GNU patch. Both source
hashes are checked. The measured default features exclude that module.
Validate both compiled children on the registered schedule. The external driver [child.sh](child.sh) caches
by commit, compiler and flags, checks a two-binary manifest on each use and
executes the ordinary ab child mibz2 in a fresh process. The caller verifies
each compressed digest before opening the measured child. No helper times
a replacement kernel. The child pays file opening, scanning, the complete
inverse, scratch, delivery and the normal consumer hash. Raw wrapper output
also names the binary and input. The cooperative evidence retains driver
and wrapper digests, file descriptors and output hashes. Do not infer worker
occupancy from the outer shell thread count.

Use the i9-10900K with ten cores, twenty unrestricted logical CPUs,
unpinned, requesting 1, 4 and 10 threads. Two balanced cooperative
batches of eight measured pairs, one warmup each, 1,200 seconds per
batch, 2,400 overall. Retain the 60 s settle, 2 s busy check, 100 ms
prespin and sysfs regime. One attempt. No repeat for an inconvenient result.

Use canonical Wikidata, 11,854,933 compressed bytes. For text, random and
records use ab gen 16 with the fixed tree 88178376434fea67bcdb08db1eecc4f73f2ed1f6.
The .ab16 files are SHA-256 manifests. A differing shallow-clone fallback
fails. Both arms read the real streams. Before measuring, verify the SHA-256,
delivered length and streaming hash from each binary at all three widths
against [the independent references](data/reader/identity.jsonl). Refuse
missing, stale or incomplete evidence.

## Decision

Verify the host named in the final receipt, the pin, archive SHA-256 and
evidence commit, and both registered balanced batches. physical.py checks
the registration, source carry, roles, completeness, checksums, regime,
grid, timings, exits and output identities. Report median times, throughput,
paired candidate/stock geometric ratios and 95% intervals using the existing
coop_decoder.geo_ci. Report CPU, final-byte latency, wins and peak RSS as well.

Advance to a separate adoption review only when all of these hold.

* At one or four threads text wall point is at most 0.97 with upper bound
  below one and CPU point at most one at that same width.
* No primary wall lower bound above one at any count. Report the shared
  primary trade-off assessment too.
* No random or records wall lower bound above one or point over 1.05 at
  any count. Preserve both one-thread records results in the readback.
* Hold for cost review on a CPU lower bound above one and point above 1.03
  together in any cell, a median RSS ratio above 1.10, or maximum candidate
  minus minimum control peak above 64 MiB.

This screen cannot authorise adoption, a new default, or a release. The
separate ordinary registration, safety and performance rules still apply.

```sh
p=research/composition-probes/lf-stop-distance
pin=$(git rev-parse HEAD)
python3 -B "$p/physical.py" --carry "$pin"
just validate-bench-lf-stop-distance-i9
# Only for a verified final archive
python3 -B "$p/physical.py" "$bundle" "$pin"
```
