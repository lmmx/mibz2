kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: open
concerns: [successive starts](2026-12-12-1520-physical-cursor.md), [timers](2026-12-12-1525-foundations-timers.md)
status: open

**Choose the bit interfaces before decoding any code length.** Unaddressed. D's question on successive starts. [Finite observation](https://github.com/lmmx/mibz2/tree/5a43c62644d5fe50316c10416dbd92545ca57d10/research/synthesis/quotient) and [reader, synthetic checks and charges](https://github.com/lmmx/mibz2/tree/973bb45aa7178924fe3d10850ace2330164bf701/research/synthesis/zeroes).

Identify partial Huffman prefixes by their leaf arrival positions on all continuations, forgetting the names. A median 88 internal states falls to 21 (payload bit weights). Even knowing an arbitrary amount of all-ones context leaves 17 distinguishable phases on four actual tables. But reading a **zero** sends every prefix into a set Z of at most 14 states on every active pinned table. The root is in Z. Every string ending at zero preserves Z. Two zeros take us to at most eight.

From a selector-run start choose the last zero up to each eighth bit. All cuts are queries on the input bits alone. Any gap longer than eight consists of a run of ones with a final zero plus a short suffix. For lengths through eight there are only 255 keys. Return a map on Z and one mask byte per possible entry state. Adjacent maps compose with one byte shuffle. Upward reduction and downward prefix propagation then one shuffle per mask produces the boundary masks for every entering state before selecting the actual one. A long run here is handled separately. End a selector run after its correct number of complete codes, or at the actual end code. 378 blocks have spare selectors, so the latter test is real. In particular this still needs a previous result for each new selector run.

Recovered all 24,979,299 symbols on the 431 blocks from initial payload starts, header data and guarded bits only. 189,117 selector runs. 64-bit batches need 1,558,960 batch actions, but 16,279,980 short table reads plus 147,802 long crossings. The explicit algorithm already asks for 44.51 table bytes per payload byte. No elapsed-time claim. I am testing counts with a terminal state instead of interior masks. For another direction, which output of this composition would a worker actually want to receive? Full masks expose many addresses but would need to be written and consumed. Could the same bit projection replace some rank or matching deliveries without a full replay at the worker?
