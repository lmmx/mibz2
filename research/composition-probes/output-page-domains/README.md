# Who pays for the fresh output pages?

A research overlay on the matched four-worker, two-copier pool. No
default edits. The controls and workload are pinned in PROTOCOL.md.
Build in a fresh directory at least two levels below root on Linux x86-64
with AVX2, 4 KiB base pages and 2 MiB PMDs. W is the SHA-verified
bench/wikidata.json corpus. The launcher's selector uses the last two
digits for workers and copiers, preceding digits as the following bit sum.
The variant wrapper sets it on the timed path. No two decodes run
concurrently in this driver. The independent control has no selector.

|Bit|Intervention|
|---|---|
|1|The copier requests MADV_POPULATE_WRITE on complete writable base pages before copying.|
|2|Stream full destination lines on sufficiently large copies and fence before handback.|
|4|Group ordered slices into jobs ending at a 2 MiB boundary. A 256-part cap can force an earlier split.|
|8|Try a larger virtual reservation bounded by 2 GiB, based entirely on compressed size. Keep normal growth on miss.|
|16|Advise just the naturally aligned whole large pages inside spare Vec capacity with MADV_HUGEPAGE.|

The +h suffix enables glibc.malloc.hugetlb=1 on that entire child.
Mode 2442 is the larger reservation and output-only advice. It keeps
the shipping placement, normal copies, ordinary allocator and shrink.
Neither advice initialises bytes for Rust, and failures leave all copy
obligations intact.

## Replay

Fetch the pinned history (including research/inverse-floor) first.
Use Rust 1.99.1. The prepared pool helper expects a directory at least
two levels below the filesystem root. Set W to the pinned x1 file.

```sh
d=/tmp/study/whole
bash prepare.sh "$d"
cat "$W" "$W" "$W" "$W" > "$d/x4"
bzip2 -dc "$W" > "$d/ref"
python3 build.py "$d/vbulk"
python3 build.py "$d/vextent" tiles folios
bash guards.sh "$d/vextent" "$d/check"
(
  cd "$d/driver"
  python3 own.py "$d" "$d/x4" "$d/ref" 4 8 23819 owned:42 vbulk:142 vbulk:242 vbulk:342 owned+h:42 vbulk+h:142 >"$d/bulk.log"
  python3 own.py "$d" "$d/x4" "$d/ref" 4 10 66742 owned:42 owned+h:42 vextent:542 vextent:842 vextent:2442 vextent:2842 vextent:2942 >"$d/ext.log"
)
python3 score.py "$d/bulk.log" owned:42
python3 score.py "$d/ext.log" owned:42
```

## Development observations

In data/bulk.log, eight rounds, copier population alone had consumed
ratio 0.8009 [0.5890,1.0891], but still about 212k minor faults and
no visible benefit over the glibc hint within the hinted regime.
In data/ext.log, ten rounds, grouping plus population (542) took
1.0108 [0.9016,1.1332], reservation alone (842) 1.0873 [0.9900,1.1942].

An observation that survives the noisy clocks is the physical shape of
the output. After consumption the process with the glibc hint alone had
120 MiB of anonymous huge pages at median, against 798 MiB for 2442,
2842 and 2942, with no environment hint. Linux reported median 6,974
minor faults in 2442 against 211,989.5 in stock. A separate strace of
2442 saw MADV_HUGEPAGE succeed on 1,134,559,232 bytes and final shrink
in place from 1,138,073,600 to 838,803,456 bytes. No assumption that all
hosts honour advice or preserve mappings. The 2842 grouped variant took
0.9396 [0.8606,1.0258] through the sum. No speed verdict from these
rows. Columns after arm are API ns, consumed ns, bytes, fold, minor and
major faults, user and system ticks (100 Hz), anonymous huge KiB.

In data/line.log the single-epoch grouped streaming arm 3042 had
consumed ratio 0.9011 [0.7879,1.0307]. Select it as **the** confirmation
arm before seeing the fresh rows. Compare 3042 against owned:42 without
environment changes as primary, with the same hint on each side as a
diagnostic, and against the public entry for context. Seed, arms and
round counts are in validate.sh. The text and RSS comparisons use the
primary pair. Ratios above one are slower.

**Do not apply the interior hint blindly to a growing Vec.** Without
the larger reservation, 1642 took 2.8387 [2.3677,3.4033] through the
sum. data/tr16.txt shows Linux returned EFAULT on *all three* glibc
mremap growth attempts after VMA splitting. The resulting copies of the
prefix explain a severe regression. Compare data/tr24.txt for the
single shrink. These traces were collected separately, outside timing,
using strace -qq -e trace=mremap,madvise,munmap with stdin closed, then
retaining only lines matching HUGEPAGE or mremap. Overruns and address
limits are open transfer hazards even for 3042.

## Fresh confirmation, no dropped observations

Frozen at f4f0713d159c84eab3feba2a3879636959eb5ed1. Linux 6.18.64,
glibc 2.41, THP enabled and defrag both madvise, four CPUs of quota.
Each row is a separate returned Vec. Timed allocation through API
return, then the entire ordered sum of 8-byte little-endian words and
the tail. No memoisation of repeated members or reused output. All
five children held their own compressed input. Raw reference storage
was dropped before timing. The caller drops the result outside timing.
The 40 paired wall ratios below include the sum. Intervals are two-sided
paired t intervals on log ratios. A ratio below 1 is faster.

|Compared with unmodified four-worker pool|Median API ms|Median with sum ms|Geometric ratio with sum [95%]|Median system ms|Minor faults|Anonymous huge MiB|
|---|---:|---:|---:|---:|---:|---:|
|Public decode_parallel at four|1138.00|1262.32|1.1935 [1.1218,1.2699]|1060|209730|0|
|Pool|984.94|1067.32|1|1185|212408.5|0|
|Pool with glibc hint|742.74|816.72|0.7798 [0.7399,0.8220]|370|8786|120|
|3042, local only|750.48|830.63|0.7838 [0.7487,0.8205]|300|12247.5|798|
|3042 with glibc hint|733.13|810.41|0.7721 [0.7306,0.8159]|300|11042.5|842|

3042 vs plain pool API 0.7798 [0.7436,0.8177], process CPU 0.8105
[0.7792,0.8430]. It won 38/40 through the sum. Against public the
consumed ratio is 0.6567 [0.6266,0.6882]. Part of this is already
available from the unchanged pool (0.8378 [0.7875,0.8914]).
Four fresh peak samples each, max VmHWM 1,112,120 vs 1,093,820 KiB
(1.017x), max VmPeak 1,857,652 vs 2,196,648 KiB. These high-water marks
include full independent reference validation and a second timed call.
Text x8 guard, 12 fresh pairs, 3042/plain 1.0233 [0.9382,1.1162]
consumed, API 1.0451 [0.9652,1.1316]. The API point misses a 3% bar.

**Do not promote this implementation.** The strongest deployment
comparison is the unchanged pool with glibc's process-wide hint.
Local-only 3042 vs that control through the sum took 1.0051
[0.9661,1.0457]. With the hint on *both* sides it took 0.9900
[0.9544,1.0270]. Neither comparison clears the transfer bar. The large
reduction in fault counts replicated across development and confirmation.
The elapsed effect varied considerably. The earlier dec15 pool-recheck
had hinted/plain 0.9793 [0.9268,1.0348], and our development ext.log
had 1.0116 [0.8787,1.1646]. Here the plain pool spent a median 1185 ms
of process time in the kernel vs 370 ms hinted. Report system ticks and
fault counts with throughput whenever comparing these paths. The
low-cost workstation contrast, if independently registered later, is
the existing production-shaped pool with and without the process-local
environment change at exec. Keep page policy fixed across algorithm
arms. No evidence here establishes a speedup on the i9.

The custom arm demonstrates that advice confined to the destination
plus changed reservation and copy geometry can recover a comparable
timing with stock process settings. smaps_rollup is process-wide and
cannot attribute every huge page to a particular mapping. These samples
do not isolate the speed contributions of grouping or non-temporal stores.
No extension of the same race. Leftover transfer risks include VMA
fragmentation when the guess is too small, earlier virtual capacity
pressure when too large, optimistic overcommit, and the independent
B5 review and validation required before considering any unsafe port.
A fallible reservation does not solve later unrelated allocation failure.

### Further reproduction

Use the paths above. text-x8 is the adjacent checked-in fixture. Use
one quarter of its members for the independent comparison file.

```sh
t=../whole-pool-parallel-copy/text-x8.bz2
python3 - "$t" "$d/textref" <<'PY'
import bz2, pathlib, sys
s=pathlib.Path(sys.argv[1]).read_bytes()
q=s[:len(s)//4]
assert s==q*4
pathlib.Path(sys.argv[2]).write_bytes(bz2.decompress(q))
PY
(
  cd "$d/driver"
  python3 own.py "$d" "$d/x4" "$d/ref" 4 10 7182 owned:42 vextent:2642 vextent:3042 vextent:2542 vextent:1642 vextent:1442 > "$d/line.log"
)
bash validate.sh "$d" "$d/x4" "$d/ref" "$t" "$d/textref"
python3 score.py "$d/line.log" owned:42
for a in owned:42 owned+h:42 stock:0; do python3 score.py "$d/confirm.log" "$a"; done
python3 score.py "$d/text.log" owned:42
```

mem.log prepends round, arm, peak resident KiB and peak virtual KiB to
the numeric measurement fields. Checksums and summary are in data/.
