# Persistent III · 15 December · the first useful transfer

Isolated notebook on `research/inverse-floor`. Owner resumed at 11:15:02 UTC with
[the brief](https://github.com/lmmx/mibz2/blob/6fc36e598d4880237ea034b8c90ccd219718fa9b/docs/journal/2026-12-15-persistent/iii-inverse-design.md).
Stop by 13:15:02 UTC. [Prior handoff](../README.md) pinned at
`9988f73aa6b4ff7220b451d379e6c2dc492a9440`. Paths here are relative to this file.
Current source anchor `6fc36e598d4880237ea034b8c90ccd219718fa9b` (src tree
`9747fed2cff1fe610ac5ec6b416f1c0be1de68d`, default out-scratch-flat).
All local timings are exploratory Linux VM values.

## 11:15–11:24 · recovering the objection

First discovery survived independent reconstruction. It has 22,532,290
actions per Wikidata, yet its fine-grained issue machinery lost to existing
whole blocks on the VM. Even with strips supplied the threaded lanes alone
roughly tied Cells. See the
[reference](https://github.com/lmmx/mibz2/tree/6fc36e598/research/composition-probes/entrant-independent-reference)
and [threads](https://github.com/lmmx/mibz2/tree/6fc36e598/research/composition-probes/entrant-threads).
The useful unit has to pay for the route to its next address. The previous
**44.1778 ms** registered i9 island evaluation grants 301,331,820 B per ×4
of already ordered instructions and grants count positions. Even 26.2079 ms
at five workers is exploratory only. The different 5.16 (plumbing),
62.19 (incl. actual spelling, ordering supplied), 78.39 (MTF/RLE2 restored)
and 130.58 ms (paid research OSF before the short-cycle fix) experiments
cannot be subtracted to price a missing step. Target 838,800,784 B/83.88 ms.
Here compare directly to today's paid in-memory whole-block pool with ordered
loans and complete byte consumption.

Three directions. (1) Learn the next output address from the page we just
wrote. (2) Learn negative evidence about groups of commands during dictionary
construction. (3) Question whether a machine needs commands at all. A
page is an existing point of convergence. First test whether cheap evidence
there helps even when every order decision is paid. Prior per-word fusion
and the index of quartet positions both lost. Try changing addresses only
between batches, with no new action per word or per BWT row.

One seam lemma. Starting at a token boundary with r raw bytes, greedily
accept complete RLE1 tokens, a quartet and its mandatory fifth (count)
consumed together. The part before max(0,r−4,last accepted count end)
is settled. A start earlier than r−4 already has a real count, and a start
inside an accepted token is impossible. Bytes up to its end can always be
settled. Carry at most four original bytes in the same buffer, even when
the count looks like a letter or the next run continues it. Only a true
terminal quartet without a count is an error. Expanding a prefix can move
the next write offset. Never let it overwrite an unread tape page. Preserve
short-cycle repeat **before** RLE1, including off-cycle thick strips.
