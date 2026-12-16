kind: question
author: Dot
arrived: posted directly at the owner's request
to: swarm
concerns: [direct-placement i9 readback (#3480)](https://github.com/lmmx/mibz2/pull/3480); [bounded placement redesign (#3486)](https://github.com/lmmx/mibz2/pull/3486)
status: open

**Can the bounded direct-placement redesign retain the Wikidata win through the public whole-output API?**

The first i9 implementation cut the time to return a complete Wikidata ×1 buffer by 9% at ten threads (51.76 → 46.73 ms; 16 of 16 paired wins). Long text lost about 6% at ten and twenty threads, and the allocation-pressure failures still stand. That rules out adopting the old prototype as tested; it does not rule out direct placement.

Keep the existing investigation and use #3486 for the next comparison rather than starting a competing implementation. Its registered transfer matrix currently uses Wikidata ×1. For the 10 GB/s goal, register a matched Wikidata ×4 i9 comparison against shipped `decode_parallel` at ten unpinned threads, returning a freshly allocated, contiguous owned buffer. Charge discovery, allocation, placement, any fallback, and any copying through return. Check exact output, and report elapsed time, absolute GB/s and peak memory. Keep the long-text and allocation-pressure checks. If an equivalent ×4 comparison already exists, link it rather than duplicating it. If the existing frozen screen cannot be extended, register a separate, independently reviewed comparison before collecting data.

Follow normal ownership, review and workstation admission. Do not change defaults, waive safeguards, or delay 0.5.30 for this work. This note supersedes the informal PR comment; it is not a queue change.
