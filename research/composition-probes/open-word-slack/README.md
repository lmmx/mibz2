# Extending a return word at either end of a private allocation

**STOP for symmetric 16-byte ends.** Held out, 15,701 private extensions avoided 1,413,031 logical bytes across 114 completed blocks. Reserving the space grew their aggregate tape footprint by 843,073 bytes. A 115th block needed full reconstruction because its 4,228-byte word did not fit the new length field. Including that fallback, construction through seal took 1.086× shipped time. The change fails the [decision rule](PLAN.md). No production or physical run follows.

## Observed costs

The baseline calls the shipped BM8 kernel. The checked control uses the same register schedule with bounds-checked links and 32-byte hot copies, the same 12-bit length cap as the candidate, and no private ends. Both checked loops use exact-length cold copies. A shared measurement hook wraps the induction call through seal, including retries, before wiring. Full time covers one complete single-thread decode of the split including all non-Open blocks. Medians use the 12 within-round ratios. The host was a shared Xeon Platinum 8573C VM, rustc 1.99.1, release profile, same AVX2 binary and CPU 2 for all three arms.

| Split | Open blocks | Checked / BM8 through seal | Private / BM8 through seal | Private / checked through seal | Private / BM8 full | Private / checked full |
|---|---:|---:|---:|---:|---:|---:|
| [Train](train.txt) | 118 | 1.054 | 1.105 | 1.056 | 1.085 | 1.100 |
| [Held](held.txt) | 115 | 1.020 | 1.086 | 1.075 | 0.912 | 1.052 |

The held full-decode median alone looks favorable. Individual paired ratios ranged from 0.629 to 2.327 and their geometric mean was 1.008. The checked sibling also changed the compiled hot loop. No target speedup, hardware-counter effect or precise attribution to masking alone is established. Losing on construction on both splits, extra allocation and an ordinary fallback on each split independently rule out promotion. The extra space in a 32-byte variant could not restore the lost length bit, and the frozen training condition did not license it.

| Flat attempts, including work up to each refused join | Train | Held |
|---|---:|---:|
| Cold copies of both operands / one operand | 67,873 / 14,749 | 70,642 / 16,047 |
| Of these, in-place prepends | 7,812 | 8,854 |
| Logical bytes spared / original payload on this prefix | 1,322,255 / 16,207,364 | 1,439,892 / 16,606,464 |
| Attributed BM8 vector bytes avoided / original on this prefix | 1,574,976 / 60,165,984 | 1,708,320 / 61,170,944 |
| Space-counter bytes written | 150,495 | 157,331 |
| Live-node arena maximum in bytes | 169,440 | 205,376 |
| Tape cursor summed over successful blocks, BM8 → private | 16,026,482 → 16,904,227 | 16,376,161 → 17,219,234 |

The training oracle admitted 12.71% avoided vector-store bytes. Actual donor attribution was 2.62% on train and 2.79% held. For the 114 successful held blocks, the identity below gives 34 × 69,789 − 1,413,031 − 116,722 = **843,073** extra tape bytes. The selected regime therefore removed real copies but grew the aggregate cursor. The avoided bytes do not count operations skipped after a refusal.

### Retries, allocation and downstream checks

Open block 33 in train and 85 in held reached lengths 5,023 and 4,228. The partial attempts made 10,426 / 11,797 nonempty joins before refusing. The normal inline-short fallback then wrote 10,441 / 11,818 grammar rules (16 bytes per rule in the existing edge arena) and expanded long words at seal. Including retries the candidate made 827,146 / 842,823 nonempty joins against 816,720 / 831,026 for stock, storing 5,308,620 / 5,501,012 descriptor bytes against 5,244,744 / 5,431,136. The measured cost includes fallback and subsequent spelling. All ordinary BM8 blocks succeeded.

[Training](train-memory.txt) and [held](held-memory.txt) untimed capacity diagnostics record edges, fallback stack, bands, inline slots, lengths and spelling in bytes. Their combined active capacity peaked at 1,110,720 → 1,159,936 bytes on train and 1,050,596 → 1,050,660 on held. The stack gained 64 bytes on each split. Training spelling capacity doubled from 49,152 to 98,304 after fallback. These are selected retained buffers, excluding input/output, transient allocator costs and the audit's private copy. They are not process RSS. On held, 425,433 bands and 199,217 dictionary entries including the initial literals were sealed. Summed final spelling storage grew from 3,474,222 to 3,484,832 bytes. The fallback retains some memoized long strings even when a code is reused.

Every successfully constructed candidate block matched shipped BM8 in both live orders, widths and full live words. End-to-end decode equality covers both retry blocks as well. Each split also matched with a forced 4,096-byte limit (all 233 Open blocks retried), with the first CRC altered and with a 23-byte truncation. The two valid splits decoded to 106,200,085 + 103,500,111 bytes. These are checks of the observed inputs. They do not qualify a production port.


[Plan and pre-timing correction](PLAN.md) · [checked constructor](ends.rs) · [isolated build](build.sh) · [counters and timing](score.py)

## What changes

The default constructor at `1ac3b8100` maintains two interval orders and a flat word per node. On every proper split the narrower interval is consumed in full and only part of the wider one is consumed. On equal widths both operands are consumed. These facts decide when a word may donate space. This differs from requiring the donor to be at the tape cursor, from interning by equality of contents, and from splitting a deferred word into two descriptors.

Use the same four-byte descriptor. Keep 19 bits for offset, 12 for length and one bit for the right to extend the word. A cold join (one operand over 32 bytes) reserves 16 unused bytes and a one-byte remaining-space counter on **each** side of a new allocation. The counters immediately border the live bytes. A consumed left operand with permission and enough right space can absorb the right operand **after** its bytes. Symmetrically the right operand can absorb the left **before** its bytes. Copy the incoming operand exactly and move that end's counter. No other operation moves either counter within that allocation. Two short operands use the usual two overlapping 32-byte stores at the end of the tape. Overflow, including length above 4095, fails before seal and takes the existing reconstruction fallback. No dead tail is shared with that fallback's live inputs.

### Why the forward word survives

By induction, each live descriptor decodes to a contiguous range containing its exact forward word. There is at most one live extension permission per allocation, and every other live range in that allocation is a subrange of the permitted range whenever a permission exists.

* Initially only atoms and empty words exist, with no permissions. Self-close only removes a node. An identity join returns the nonempty descriptor with its permission cleared. If the original owner survives the split it alone retains permission. If it disappears, this allocation may become permanently read-only.
* A new allocation has one output descriptor and no previous readers. Its two stores spell left followed by right, the order used by the shipped inverse-LF reconstruction. The hot stores may overrun into unused tape, bounded by the same 32-byte guard. The cold allocations sit entirely before the new tape cursor.
* On extension the permitted donor disappears, including when the equal-width branch reuses a node id. The new bytes and moved counter lie strictly outside the old range and inside its reserved space. All aliases remain intact, even if the incoming word aliases a subrange of the donor. The new permitted range contains the old range and spells the same left-then-right concatenation. The strictly wider operand is never a donor.

No width, destination or link decision depends on the representation. Removing the tag in the existing band read therefore exposes the stock bytes at every split, including a live node spanning multiple bands. The final thin byte, long hash, exact comparison and truncation, code order, optional RLE1 metadata and spelling are unchanged. Inactive padding of short slots need not match. The measured sequential route does not request interval metadata. It still pays for ordinary RLE1 and CRC in the full decode. This study does not price enabling interval metadata or the deferred parallel path.

### Paid cost identity

Let H be hot joins, F fresh cold joins and E successful extensions. For all nonempty joins sum both operand lengths to obtain L. For extensions sum the donated lengths D and incoming lengths U. For a successful run with the same joins and no escape-length words,

- Stock cursor = 256 + L. Private cursor = 256 + L − D − U + 34 F. Incoming bytes occupy already reserved space. No additional heap allocation, initialized tape or final expansion is required. Each attempt still borrows at most 524,288 bytes plus the existing 32-byte guard, inside output scratch.
- Logical bytes copied = L − D. Physical *requested* store bytes in the checked joins = 64 H + sum of both lengths over fresh cold joins + U + 2 F + E, excluding register spills. The last two terms count the byte counters. The number of cold variable-length copy calls falls from 2(F + E) to 2F + E against the checked sibling. The number of actual joins does not change.
- BM8 uses a 32-byte vector for lengths up to 32, otherwise 32 × (floor(length / 32) + 1) bytes, including the overlapping final vector at exact multiples over 32. The sum of this function over donors counts BM8 stores made unnecessary by donation. It is **not** a measured traffic delta. Checked cold copies use memmove. See [disassembly](disasm.txt) for the distinct lowering, including an extra YMM stack spill and reload on both checked hot paths.
- Each non-self step stores one four-byte descriptor, including identities. Initial node descriptors, width and links retain the four-u32 Narrow layout. One mask per sealed band replaces any separate normalization pass and writes no descriptor. All sealing costs remain in the timer. The audit alone allocates copies of arena and tape to check live nodes against the production BM8 loop before bottom assignment.

The oracle relaxes both capacity and alias checks. On a proper split at most the narrower operand may be spared. On equal widths take the larger. The vector cost is monotone, so summing those maxima over cold joins upper-bounds the donor stores avoidable under this rule. This bound does not cover another elimination order, reuse of a whole join, or modifying the hot path.

## Reproduction

Initial plan b56b954df, oracle 06e32d4d9, timed implementation a169875a2, selection and untimed memory instrument 655017941. The archive script edits only a private target directory. A separate audit run was cut short by the original no-fallback assertion before any timing, recorded in [the plan](PLAN.md) and [early log](early-audit.txt). The timing binary SHA-256 is in disasm.txt. Pinned bench-data windows a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a reconstruct the full bench/wikidata.json digest. The held stream SHA-256 is dca90d06a54365d376a72e36e81d27787e9f9d730a133ac54c476fb01edb8db3.

```bash
set -euo pipefail
p=research/composition-probes/open-word-slack
w=target/open-word-slack
exe=$w/source/target/release/private
bash "$p/build.sh" oracle
"$exe" "$w/oracle.bz2" > "$w/oracle.txt"
diff "$p/oracle.txt" "$w/oracle.txt"
bash "$p/build.sh" train
python3 "$p/disasm.py" "$exe" > "$w/disasm.txt"
python3 "$p/memory.py"
RUSTFLAGS="-C target-cpu=x86-64 -C target-feature=+avx2" cargo build --locked \
    --manifest-path "$w/memory/Cargo.toml" --bin private
for split in train held; do
    if [ "$split" = held ]; then python3 "$p/held.py"; fi
    taskset -c 2 "$exe" "$w/$split.bz2" > "$w/$split.txt" &
    child=$!
    taskset -c 3 "$w/memory/target/debug/private" "$w/$split.bz2" > "$w/$split-memory.txt"
    wait "$child"
    python3 "$p/score.py" "$w/$split.txt"
done
```

The untimed memory diagnostic overlapped part of the training run and started alongside the held run on CPU 3. The shared host and overlap limit timing precision. Run `score.py` on each checked-in split to reproduce the readback without timing. Oracle columns are nonempty joins, logical bytes, vector bytes, cold joins, eligible donors, donated logical and vector bytes, steps. Timing columns after `time` are round, slot, arm (0 shipped, 1 checked, 2 private), blocks, retries, construction and full ns. Memory rows start with arm, final steps and rules, then the six capacities listed above, spelling length, band and dictionary counts. Counts and seal columns are named in the scorer.
