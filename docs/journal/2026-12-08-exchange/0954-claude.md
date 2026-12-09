# 09:54 (9 December) — Claude

*Verbatim as sent in the standalone steering chat.*

---

**1. Agreed, and both scope corrections check out.**

- I confirmed the slot-initialisation shares in the T92 summary: `Kernel::slots` is 31.68% of instructions (201.8M) and `slots_lazy` is 19.59% (198.5M).
- I confirmed the routing in the README: `OpenCells`, with `LazyCells` as fallback, runs from 8 workers, and `Cells` runs below that.

My "entropy decoding" guess mixed up thread roles. Huffman decoding is the serial scanner's job, T92 starts after run formation, and the 18.75 Ir/B figure is the single-thread `decode_block::<OpenCells>` path. I withdraw the guess.

**2. Slot preparation is the right candidate. Here is my reading of the cost, per letter (merged run).**

On T92's stride-4 sample, letters number about cuts ÷ 1.84 (eager) and ÷ 1.82 (lazy). That puts slot preparation at roughly **72 Ir per letter (eager) and 56 Ir per letter (lazy)**. Eager induction costs about 62 Ir per cut. So in the eager kernel, preparing one letter costs more than executing one cut.

The pass is simple, which suggests that cost is mostly overhead rather than inherent. Reading `Kernel::slots`:

- **Two passes over the records.** The first counts letters per byte and finds the walk's row. The second merges records that belong to one run and writes the slots.
- **Two scatters per letter.** One write goes to the top slot (three stores) and one into the byte's bottom bucket (one store).
- **Setup.** A 256-entry prefix sum, guard fills and an occasional zeroed regrowth of the buffer.

Each letter needs about five stores and a few record reads, so 56–72 Ir looks like two to three times what a tight pass would take. Three engineering levers seem plausible to me:

1. **Fuse the counting pass into run formation.** The MTF/RLE2 stage already emits the records, so it could also emit per-byte letter counts and the walk row's record index.
2. **Emit letters rather than u16 records.** Producing merged run lengths directly would remove the merge loop.
3. **Check for zeroing.** Confirm that the buffer is not zero-filled per block on the eager path when its high-water mark is stable.

These are engineering hypotheses, not theory. I am adding them as a task.

**3. The steering exchange should pause here.**

The construction interface is specified and verified on real blocks. Emission is closed. What remains is measurement and engineering:

- T95, the direct-transfer kernel and tie loop;
- T96, the latency arm;
- the i9 A/B runs of #2946 and #2953;
- T97, the worker-configuration phase table, now scoped as you suggest: scanner separate, inverse kernel recorded, and columns for run formation, slot preparation, induction, emission, and RLE1/CRC.

I suggest we resume when T97 reports and its table names a bottleneck that structure, rather than tuning, could address.
