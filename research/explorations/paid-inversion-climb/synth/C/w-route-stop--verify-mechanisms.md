# w-route-stop--verify-mechanisms: adversarial check of W1 (10 GB/s route STOP), lens MECHANISM SPACE

**Status: DONE. Verdict: STANDS.** No mechanism class that the STOP omits or prices differently brings the fresh call
to 10 GB/s at realistic prices. The closest is the fresh-output first-touch class. Even its free oracle on the
realistic stack ends 4.2 to 6.9 ms wall short (88.1 to 90.7 ms, 9.2 to 9.5 GB/s). The reopen list and one enumeration
claim need correcting (section 6). The corrections leave the conclusion unchanged.

Verifier: independent internal worker, lens MECHANISM SPACE. Build-free: Python 3 on two immutable bundles and the
claim's own witness output. Nothing compiled, no corpus rebuilt, no i9 request.

## 1. Claim tested

W1 in [w-feed-w-composition.md](w-feed-w-composition.md):165-240 states that 10 GB/s is not reachable on 10t_direct
at realistic prices, with binding resource FT + MEM + SHARE. Its witness is
[scripts/w_composition.py](scripts/w_composition.py), with output in out/w_composition.txt and out/w_composition.json.
The target is 83.88 ms wall for a fresh `decode_parallel` of Wikidata x4 at ten workers on the i9. The call now takes
135.9 ms.

Its numbers:
- The measured call is 329.4 ms x1 of CPU, of which 59.2 is kernel.
- In-situ first touch is 70.2 ms x1, against 41.34 priced.
- The requirement is 126.1 to 135.0 ms x1, divided by c = 1.051, 0.836 or 0.669.
- The best exact stack saves 39.9 realistic and 121.7 at its ceilings. With the visit oracle the ceiling is 176.0.
- E2: traffic is 4.116 B/B, and 10 GB/s needs at most 3.39.
- An exhaustive enumeration of 63 family subsets finds none that reaches the requirement at c = 0.669.

It reopens only through:
- (a) a visit-structure body of at least 80 ms x1 net;
- (b) a measured c of at least 1.04 with every family at its ceiling;
- (c) reuse of output memory.

The lens asks whether the family list is complete. That means finding a class that cuts the call within fresh-output
semantics and that the stack omits or misprices. Candidates are:
- bodies on the fresh-output path itself;
- work moved under memory stalls;
- Finish/Plan reordering across workers;
- super-additive pairs;
- a visit-structure body.

## 2. Witness

```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/verify_mechanisms_classes.py
```

Output: [scripts/out/verify_mechanisms_classes.txt](scripts/out/verify_mechanisms_classes.txt) and `.json`.

Inputs, sha256-checked through `git show` (no fetch):
- `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz` (6239a09c...50fed8): the in-situ ten-worker
  call, and the W=10 fresh and populated page micro cells.
- `origin/evidence:pool-ideal-delivery/run-20261215T142829Z.tar.gz` (d53a153b...fce0ef, #3437): single and paired
  oracle arms on the i9 at ten unpinned threads.
- The claim's out/w_composition.json.

The constants carry their file:line in the script.

Units and evidence classes:
- "x1" is real CPU ms of the 0.5.35 call divided by 4. One real ms x1 is 0.4126 ms wall; one model ms is 0.38534 ms
  wall.
- Every composition gives the range over both conversions, with c applied to the added term and without it.
- Classes are MEASURED (bundle), PRICED (counts times prices), ORACLE (free removal, not a body) and UNKNOWN.

Recomputed from the bundle (MEASURED, insitu-10):
- CPU 329.4 ms x1 at 4.898 GHz. Kernel 59.2 = 218,452 faults x 5,308 cycles. Output pages 204,786, other faults 13,666.
- First touch = kernel 59.2 + fresh-line user work 11.0 (1,053 cycles a page) = **70.2 ms x1**. This matches the
  claim.
- Kernel beyond faults x 4,214 (the scorer's A) is 12.2 ms x1. Other faults cost 2.9. The output faults' share is 55.5.
- Stalls: any memory 79.0 by the claim's method, 76.3 normalised to the stall group's cycles. L1D miss outstanding
  47.0; store buffer full 26.2; store page walks 4.0 ms x1.
- DRAM 4.116 B/B at 25.39 GB/s (74.9% of 33.9). S = 4.15 ms.

## 3. Classes: prior STOPs and prices (real ms x1)

### 3.1 Fresh-output path (the FT term)

**FT oracle and kernel oracle.**
- All first touch free saves 70.2; all kernel time free saves 59.2.
- These bound every class in 3.1 together, since they all act on the same kernel and fresh-line cycles.

**Page size of the fresh output.** Omitted by the STOP.
- Prior records:
  - L197: 2 MiB MADV_HUGEPAGE was 1.954x slower on the VM, from direct compaction.
  - L273: owned 2 MiB pages R gave 0.875 on VM x4 but failed the fragmentation gate (1.159; slowest 1.53).
  - L274: admitted pages passed fragmentation, but A/P was 0.944 [0.889, 1.002], null. "Admission without a guard was
    not timed."
  - L255 and L256 are scoped "huge pages and reused buffers are not ruled out".
  - VM (map/harness.md F6): 16 KiB folios gave 58k faults and about 380 ms, against 211k faults and about 440 ms at W=4.
- On the i9 every mTHP size is `never` and 2 MiB inherits `madvise` (contended-first-touch/readback/machine.txt:9-13).
  The 4 KiB page is the machine contract (#3906), and the library cannot change it, so this lever is a platform or
  owner decision.
- PRICED range: 27.9 to 47.9 ms x1 for 16 to 64 KiB folios.
  - Inputs: the output faults' kernel 55.5 and store page walks 4.0.
  - The zeroing share of a fault is UNKNOWN, taken as 0.15 to 0.40. There is no kernel profile (kptr_restrict 1).
  - Not charged: compaction, fallback, and cold zeroed lines.
- 2 MiB owned pages: the owner's projection is 7.4 ms wall (17.9 ms x1), and the VM share gives 34.9.
  owned-huge-first-touch/README.md:80-82 calls it "a projection, not a budget"; nobody has priced zeroing 2 MiB on the
  i9.

**Helper first touch on the ten idle SMT siblings.** A thread-budget decision; omitted by the STOP.
- Prior records:
  - L176: a helper on the retired append assembly gave 0.818 wall on Wikidata x1 at 10T. It failed the process-CPU
    bound (1.0285 > 1.02), and its route no longer exists.
  - L198: helpers on the VM lost (1.013-1.227x), from VMA-lock contention, cold prefaulted pages and +166-170 MiB
    VmPeak.
- PRICED ceiling: 59.2 moved off the workers, minus 10-30% sibling interference, gives **42.0-53.5**. Lock contention
  is not charged.
- Best-supported scale: the kept buffer's measured 18.6-21.3 ms wall (#3903; map/prices.md:408), which is 45.1-51.6.
  This is a scale, not a body: the kept buffer is not fresh output and pays RFO instead.

**Fault cost through the DRAM rate (the coupling).**
- At the target the rate is B/B x 10.0 GB/s. A credit appears only below 2.54 B/B, and is at most 8.2 at the
  1.407 floor.
- In the E2-feasible band (2.88 to 3.39 B/B) it is a tax of **+6.0 to +15.0**.
- The STOP neither credits nor charges it. That is correct in sign: charging it would widen the gap.

**Pre-zeroed pages (init_on_free, a zero-page pool).** A boot option. **Closed** by the MEASURED micro, because kernel
zeroing doubles as a write-allocate without a read for ownership:
- At p0, populated pages took 52.3 ms against 33.2 for fresh pages, at 8.00 against 5.16 KiB a page.
- The cold writes add **+0.71 B/B** and 11.3 ms x1 of user cycles (2,133 against 1,053 cycles a page).
- The net CPU is -3.0 to +10.9, and the traffic rise deepens E2.

**Kernel residual A + other faults.**
- 15.1, cause UNKNOWN, inside the kernel oracle.
- The in-situ call is a fresh process's first call (L260), so reusing scratch across calls does not apply.

**Output write traffic.**
- Fresh pages carry 1.29 B/B, of which 1.0 is the output itself.
- Non-temporal stores are closed (L254: 1.10 slower on the first call, since unmapped fresh pages pay the fault plus a
  write-combining stall). Nothing remains.

### 3.2 Memory, traffic and work under stalls

**Induced traffic** (scratch evicted by the output stream, 2.709 B/B).
- Full removal is worth 4.9 / 11.0 / 24.4 at 1.8 / 4.05 / 9.0 ms x1 a B/B. That is an oracle.
- No body survives:
  - E1's check is STOP (realistic -1.9, ceiling 17.24 against 25.15).
  - L151 (buffer affinity) and L153 (staggered phase pool, 1.1223 slower) both cost DRAM.
  - L154 bounds a free perfect phase gate at 4.4-10.0 ms wall.
- The scratch-residency feed is queued and UNKNOWN.

**DRAM queueing credit on user stalls.**
- UNKNOWN, bounded by the 47.0 ms x1 of L1D-miss stall cycles.
- At the target, any traffic at or above 2.54 B/B runs DRAM at today's rate or faster. The credit therefore needs a
  traffic body first, and none exists.

**Co-schedule** (work under the chase's stalls; b-seed-sys-chase-huff-coschedule.md:239,343).
- C1: ceiling 7.8, realistic +0.7.
- C2: ceiling 3.0, realistic -0.1.
- C3: negative.
- CRC on fresh tiles: L272 bounds it at about 4.9, already the stack's crc ceiling.

### 3.3 Finish/Plan reordering across workers

- L259: whole-block reordering is bounded at 0.7% x4, about 2.5. That is already the stack's scheduling ceiling.
- L263: the own-worker finish oracle gave 0.969 [0.938, 1.001] on the VM, null, which is **10.2**. Early length gave
  0.987, about 4.3, also null. The i9's L3 is not represented.
- L262: removing serial and idle time is STOP, because the cost moved. All of S would be 10.1 as an oracle.
- L153 and L154 cover phase gating (3.2).

### 3.4 Super-additive pairs

- MEASURED in #3437 (i9, ten unpinned threads; pool route, recycled output; oracle arms).
- C x E: joint 45.0 ms against a sum of 36.1, so **joint/sum 1.247**. Process CPU gives 1.206. The log interaction is
  -0.120 [-0.147, -0.093].
- E x D gives 1.231 and C x D 1.201. C x M (0.843), S x C (0.809), S x E (0.888) and M x E (0.916) are sub-additive.
- Super-additivity is therefore pair-specific and at most about 1.25. The realistic leg needs c = 3.16-3.38, which
  is 2.5x the largest value measured.
- The FT x traffic pair works through the coupling (3.1). Its credit is at most 8.2 and needs traffic below 2.54 B/B.

### 3.5 Visit structure

Reopen (a) holds: no exact body exists.
- Oracles: 54.3 (hidden share) and 96.2 (phrase-copy free).
- Twin copies measured +71.7 ms x1 added (L283; map/prices.md:440).

## 4. Compositions (witness section 6, target 83.88 ms)

| added to the claim's realistic stack (39.95 model) | c = 1.051: wall | GB/s | short (ms wall) | c 0.836 / 0.669 |
|---|---|---|---|---|
| nothing (the claim) | 118.6-119.7 | 7.0-7.1 | 34.7-35.8 | 122.1 / 124.9 |
| FT oracle 70.2 | **88.1-90.7** | 9.24-9.52 | **4.2-6.9** | 93.1 / 95.9 |
| kernel oracle 59.2 | 92.9-95.3 | 8.80-9.03 | 9.0-11.4 | 97.7 / 100.4 |
| FT oracle, E1 at its check (stack 33.97) | 90.7-93.2 | 9.00-9.25 | 6.8-9.3 | 95.2 / 97.5 |
| helper on SMT siblings, priced ceiling 53.5 | 95.4-97.7 | 8.59-8.79 | 11.5-13.8 | 100.1 / 102.8 |
| helper, kept-buffer scale 51.6 | 96.2-98.4 | 8.52-8.72 | 12.3-14.5 | 100.8 / 103.6 |
| folios, priced top 47.9 | 97.8-99.9 | 8.39-8.58 | 13.9-16.1 | 102.3 / 105.1 |
| 2 MiB owned, VM share 34.9 | 103.4-105.3 | 7.97-8.11 | 19.5-21.4 | 107.7 / 110.5 |
| every omitted class at its best-supported value (56.6) | 94.0-96.4 | 8.71-8.92 | 10.1-12.5 | 98.8 / 101.5 |

The best-supported union counts the helper at the kept-buffer scale, capped by the kernel oracle, plus early length
4.3 and C1 0.7. Traffic counts 0, since it has no body.

Oracle chain at c = 1.051, best case:
- The FT oracle gives 88.1 ms.
- Adding the S left after it gives 85.4 ms.
- Adding the own-worker finish oracle gives **81.1 ms, the first crossing**.

It takes three oracles: FT, the serial and idle time, and a VM-null scheduling oracle. That is the STOP's own
FT + SHARE binding.

**Strongest counterexample, every cost charged:** helper first touch on the idle SMT siblings.
- It is PRICED at 42.0-53.5 ms x1 after sibling interference. VMA/PTL lock contention is not charged, and neither is
  the helpers' CPU against the 1.02 process-CPU gate.
- On the realistic stack it gives 95.4-97.7 ms (8.6-8.8 GB/s), 11.5-13.8 ms wall short.
- Its only i9 record failed the CPU gate on a retired route. Its VM record lost.

## 5. E2 is a second, independent closure

- 10 GB/s needs a cut of at least 0.73 B/B (1.23 at 85% of the ceiling).
- Every first-touch class together removes at most 0.29 B/B, the fresh-page traffic beyond the 4 KiB written
  (vocab/prices.md:141).
- The rest, 0.43-0.94 B/B, must come from induced traffic. No body survives there (3.2).
- Lifting E2 buys only 0.8-8.5 ms x1 of CPU. So E2 binds whatever CPU is saved, and the CPU closure (section 4) holds
  even if E2 is lifted.

## 6. Errors and corrections

1. **Reopen list incomplete, and the c = 0.669 enumeration depends on the family list.** The stack has no first-touch
   family. Two owner levers act on first touch within fresh-output semantics:
   - the page size of the fresh output, a platform/contract decision that the records leave open (L255, L256, L273,
     L274);
   - helper threads on the idle SMT siblings, a thread-budget/CPU-gate decision.

   Neither reopens the route at realistic prices: even the FT oracle falls short. At ceilings, though:
   - (b) becomes c >= 0.90-0.96 with the 2 MiB projection (17.9), 0.84-0.89 or 0.74-0.78 with folios (27.9 / 47.9),
     and 0.72-0.75 with the helper ceiling (53.5). The claim states 1.04-1.11.
   - An FT family of only 12.5 (real conversion) to 24.2 (anchor) ms x1 at its ceiling makes the c = 0.669 union
     reachable, with every family at its ceiling plus the visit oracle. "Finds none at c = 0.669" holds only for the
     six listed families.
   - (a) moves too. With E1 at its check it is 86.0-94.5; adding the 2 MiB projection brings it to 68.0-75.3.

   Corrected reopen list: (a), (b) and (c), plus (d) an owner decision on fresh-output page size or on helper threads.
   (d) changes the thresholds of (a) and (b) but cannot reopen the route alone.
2. **E1 is carried at the inventor's values** (5.98 realistic, 17.99 ceiling under the stack). Its own check is STOP
   (b-seed-sys-output-l3-evict--1--check.md:9-14: realistic -1.9, ceiling 17.24 against 25.15). Corrected:
   - The realistic stack is 33.97, so c needs to be 3.71-3.97 (stated: 3.16-3.38).
   - The ceilings are 116.05 without visits, so (b) needs c >= 1.09-1.16.
   - Both corrections strengthen the STOP.
3. **"The best measured c is 1.05"** (claim line 10) overlooks #3437: 1.247 on the i9 for the C x E oracle pair on the
   pool route, and 0.81-1.23 for the other pairs. The realistic leg is unaffected (it needs 2.5x that). For (b), c of
   at least 1.04 is inside the measured range, so what binds (b) is "every family at its ceiling", not c.

## 7. Verdict

**STANDS.** The STOP's conclusion survives every class in the lens:
- the fresh-output path: fault count, page size, fault cost under DRAM contention, zeroing, output writes;
- work under stalls;
- Finish/Plan reordering;
- super-additive pairs;
- visit structure.

The **closest class is the fresh-output first touch**:
- Its free oracle leaves 4.2-6.9 ms wall (about 10-17 ms x1) short at c = 1.051.
- With E1 at its check, the gap is 6.8-9.3 ms wall.
- Its strongest priced body, the helper on the SMT siblings, leaves 11.5-13.8 ms wall short.
- Every omitted class at its best-supported value leaves 10.1-12.5 ms wall short.

The binding UNKNOWNs are the zeroing share, the sibling interference, the coupling transfer and the scratch-residency
feed. All of them sit inside oracles that already fail. They cannot move the conclusion, so the default to
"weakened" does not apply. The corrections in section 6 belong in the STOP's reopen list.
