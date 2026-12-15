# Separate maximal strips at MTF emission

Research overlay only. No production source edits. The thin event stream is
already in retained order. The producer knows a thick run's source position
and its prefix count for that byte, exactly the two coordinates consumed by
Open's endpoint reduction. Emit that triple once, retain only the primary
singleton when it falls inside, and translate the primary by subtracting
deleted rows to its left. Reconstruct admission's original record count by
adding floor((width-1)/127) for each long run. Declines run the original
front from untouched compressed symbols. The Slot8 queues, induced words,
forward wiring, OSF tour, RLE, checksums and final assembly stay intact.

## Replay

Fetch c4c9d7e69441f0af8e40f92f492a43cf1074b561 from research/inverse-floor
and the master history. From here, with the pinned bench/wikidata.json
corpus in W and a fresh disposable directory, select RUSTUP_TOOLCHAIN
1.90.0 for the original development screen or 1.99.1 for the transfer probe.

```sh
d=/tmp/strip/replay
bash prepare.sh "$d"
bzip2 -dc "$W" >"$d/ref"
cat "$W" "$W" "$W" "$W" >"$d/x4"
python3 probe.py "$d/p1"
taskset -c 2 "$d/p1/probe" "$W" 12 >"$d/p1.log"
python3 stats.py "$d/p1.log"
python3 stage.py "$d/split"
python3 stage.py "$d/pack" plain pack
python3 stage.py "$d/both" pack
cd "$d/driver"
python3 own.py "$d" "$d/x4" "$d/ref" 4 10 2754 stock:0 owned:42 split:42 >"$d/s1.log"
python3 own.py "$d" "$d/x4" "$d/ref" 4 12 9851 owned:42 pack:42 both:42 >"$d/s2.log"
python3 ownstats.py "$d/s1.log" "$d/s2.log"
```

## Development checkpoint

Xeon Platinum 8573C KVM (5 visible, quota 4), Linux, default glibc.
Logs in evidence/. The probe checks complete raw inversion against stock
on all 233 accepted blocks (209,697,662 rows), then times the live
compact front and queue construction separately on those same inputs.
It excludes Huffman, later work and declined blocks. It observes 755,021
strips and 14,386,594 retained events replacing 16,320,934 capped records.
Additional vector capacities reached 717,840 and 98,304 bytes per scratch.
The whole screens use every block and verify every byte against libbzip2
before timing. All timed rows check 838,800,784 bytes and fold
8821857777123572288. Columns after arm are API ns, consumed ns, bytes,
fold, minor/major faults, user/system ticks and anonymous huge KiB.

* Rust 1.90.0 s1, split/owned consumed geometric ratio 1.0982
  [0.9950,1.2122]. The split lost. p1 shows the producer cost.
* Disassembly of process_chunk_slot8 showed a stack store/reload and
  scalar extracts for the iota. s2 uses four packed additions whose
  carries cannot reach live lanes within the epoch. Pack alone/owned
  API 0.8962 [0.8039,0.9990], consumed 0.9055 [0.8102,1.0120].
  Both changes together consumed 0.9057 [0.7630,1.0750].
  This compiler-specific observation cannot justify transfer.
* Rust 1.99.1 np1 (14 pairs) reduces the stock first pass to 44.20 ms.
  Split takes 25.98, but front rises from 45.59 to 68.65. Combined
  paired median ratio 1.0697. The next target is the exception handler
  in the producer. Preserve both losses.

The prototype duplicates the pinned AVX2 bitmap and MTF reader at staging
time. Its writes to the new streams are safe Rust. Production B5 review
and malformed-input qualification remain separate obligations.

### Reducing producer work, 1.99.1

Run `bash runprobe.sh "$d/p2" "$W"`, likewise p3 with argument
`flat` and p4 with `flat dual`. np2 inlines the strip and reduces the
symbol max, np3 defers all except the singleton insertion to strip
settlement, np4 writes both provisional destinations per event, advancing
only one. Paired median combined ratios 1.0370, 1.0321, 1.0657.
Dual also grows strip storage to 635,304 B and touches dead tails.
Stop the dual write. The branch needs to disappear from the serial MTF
chain without a second store. The header and execution plan in PROTOCOL.md
still apply. Use bfb02a952 for the original p1 and s1, s2 commands.

### A single maximal event and the gap coordinate

Rust 1.99.1. Use runprobe.sh as above with the following arguments after W.
Each np log contains 12 alternating pairs. The first pass and front are
both charged. The baseline uses the actual record checks and gates.

|Log|Options|Median paired combined ratio|
|---|---|---:|
|np5|events|1.0290|
|np6|events slots|0.9723|
|np7|events slots window|1.0543|
|np8|events slots gap|0.9281|
|np9|events slots gap carry|0.9523|

A single u32 holds one whole width and one byte. The raw event count
lower-bounds the old record count. Adding n/127 upper-bounds it. If
both bounds are inside outright admission, do no additional pass. In the
uncertain band count original records exactly and conservatively charge a
singleton and an extra strip. Slots use checked writes to reserved spare
capacity then one set_len. Window used overlapping bitmap words. Carry
eliminated both bitmap vectors with one incomplete integer per word.
Neither offset its new loop dependencies.

In gap, source position equals retained rank plus deleted mass. Only
strips change the difference. Keep the difference constant across thin
runs and recover the primary in one scan of at most 256 events in its
batch. No per-thin mark test. The event vector peaked at 1,435,680 B.
Full test, after preparing at 1.99.1:

```sh
python3 stage.py "$d/gap" events slots gap
cd "$d/driver"
python3 own.py "$d" "$d/x4" "$d/ref" 4 12 7751 stock:0 owned:42 gap:42 >gap99.log
python3 ownstats.py gap99.log
python3 owned.py "$d/deep" meter
python3 own.py "$d" "$d/x4" "$d/ref" 4 6 7462 deep:42 >profile.log 2>profile.txt
```

Gap/owned API 1.0155 [0.8967,1.1500], consumed 0.9988 [0.9050,1.1022].
Gap/public consumed 0.7971 [0.7039,0.9025], owned/public 0.7980
[0.7130,0.8932]. The pool explains the large gain over public. No
evidence the new representation improved paid delivery. No transfer.
The stock pool's instrumented profile (columns as in the pinned driver)
shows high and variable final copy times, 731–2708 ms summed across the
two copiers. Neither summed time nor the difference between separate
runs is a wall saving. Per-process system ticks and faults are in each row.

### Final gap checks

Build the gap arm above. From this directory run
`python3 check.py "$d/gap"` against the disposable staged source.
This compiles with overflow and debug checks, including the pinned
decode_owned body as a separate unchanged control. All 12,900 initial
synthetic blocks compared equal as errors (including the computed CRC
when available). 8,734 had a CRC mismatch suitable for a second pass
with the computed CRC, all successful and byte-equal. On 7,567 accepted
blocks the raw inverses also matched across 99,179,909 rows. The cases
include 16/17, 127/128, 254/255/256 boundaries, extreme marks, short
cycles, non-injective maps, overlong digits and very small length limits.
These are deterministic differential checks, not B5 acceptance. Run
`python3 probe.py "$d/audit" events slots gap` and then
`"$d/audit/probe" "$W" 0` for an independent strip and retained count
audit added after the timing runs. It supersedes the weak event-mode
count assertions of the early harness. The complete raw byte comparison
was present in every run.

The gap AVX2 fork preserves the original load bounds on symbols, trailing
bitmap padding, MTF steps and tail. The wrapper checks compact range and
alphabet injectivity. Each appended u32 goes through checked spare indexing
before incrementing used. Starting at zero after clear, that proves all
slots made visible by set_len are initialised. Any early return exposes no
partial events. The ordinary fallback runs from unmodified symbols. The
new decoder does extra work on rejected blocks and has not qualified on
the guard workloads. No unsafe code should move to production from this
checkpoint without independent review.
