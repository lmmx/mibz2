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
