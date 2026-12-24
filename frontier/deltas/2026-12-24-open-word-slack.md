claim: decoder-composition--open-word-slack
by: codex
outcome: done
evidence: [private-end extension](../../research/composition-probes/open-word-slack/README.md), [training](../../research/composition-probes/open-word-slack/train.txt), [held](../../research/composition-probes/open-word-slack/held.txt)

# STOP on private 16-byte ends

Full consumption permits one interval to donate space on either side of
its contiguous return word. One extension permission per allocation
preserves all older views. The ideal training oracle could remove 12.71%
of BM8 vector-store bytes. With the tag, aliases and actual space limits,
the donated operands represent 2.79% of those bytes on held-out attempts.

On 114 completed held blocks, reserving 34 bytes per fresh cold join
costs 843,073 more tape bytes even after saving 1,413,031 logical bytes.
One more held block needed full fallback. The length cap also forced a
training retry. Including reconstruction and seal, median paired times
were 1.105× shipped on train and 1.086× on held. Full decode ranged too
widely for a useful speed claim. Valid output, forced fallback, corrupted
CRC and truncation matched on each split. This closes the tested checked
representation. No production edit or physical run. Reconsider only with
a different bound on reserved space and no loss of length range.
