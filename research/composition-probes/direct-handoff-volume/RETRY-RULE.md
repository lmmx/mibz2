# What happens after a wired block declines a plan?

26 December 2026, supplementary correctness rule for S before running
the test. The review head stays fixed. The [first rule](S-RULE.md)
already covers accepted blocks, ordinary fallbacks, public errors and
growth. Those checks left one blind spot. In all 6,166 old block
transcripts, every observed ranks writer had a Program at finish.
That does not exercise the branch that drops a completed graph and
reconstructs from the compact symbols.

## Evidence and risk

S temporarily disables collection in the generic writer and restores
it for the recovered list. `try_program_ranks` then disables collection
and can decline during capture. In that case `Decoder::plan` tries the
runs front, then the full inverse. Both use the worker again. The
caller tests `Program.len` to decide whether the program is live.

Search terms include `late refusal`, `post-wire`, `forced retry`,
`marker activity`, `capacity check` and `reuse after refusal`. The
[overnight method](../../../docs/journal/2026-12-20-astra-overnight.md)
found activity left set across refusals. The [capacity test](../carried-facts/margins/README.md)
shows how a valid graph can exceed its page budget. The 48 kB
negative control there cannot reach this ranks writer, which needs
65,536 bytes before the final run expansion. We need coverage above
that limit as well.

## Challenge and decision

Use the same pin, compiler, layouts, oracle and ten inputs as the
block checks in [S](S-CHECKS.md). No timer. Test both control and S.
On every successful normal ranks capture, repeat the **same** block on
the same worker and buffer in this order.

1. Decline the ranks plan just after graph construction.
2. Decline after the page tape has been written, before the dictionary
   vectors move into the Program.
3. Decline there again and veto the runs Program at entry, forcing the
   ordinary full inverse fallback.
4. Remove the refusals and repeat the original plan.

Check the invocation and injection counts, restored metadata switch
and zero Program length on entry to either builder and before refusal.
Require the same writer and old scalar oracle every time. Compare
the final byte at every output position to libbzip2, block CRC, end
bit, level and length for every attempt. Require identical routes and
operation counts on initial and last ordinary attempts, and `valid`
on the sequence. Verify the initial records against the earlier
checks. Run the controls even where they do not reach the new code.

Predict 232, 928, 2,928 and 193 normal ranks captures respectively,
4,281 altogether. Predict at least 95% of the first two forced cases
will build a runs Program. No third forced case may publish a
Program. Report any misses in fallback shape separately. Zero
differences in bytes, CRCs, boundaries, oracle or subsequent ordinary
work are required. A mismatch blocks S even if the earlier tests pass.

Also compress alternating 66,560–69,632 and 440,000 byte windows from
128 evenly spaced starts, `i * 1,500,000`, in the canonical ×1 raw
output at levels 1 and 5. The short lengths cycle by 1,024. Check
all members in one concatenated stream with the same challenge.
Count natural page shortfalls directly at the ranks capture check
and successful unforced ranks captures in the following block.
Predict at least eight such adjacent pairs. If fewer, report the
coverage miss and design a new deterministic control before using it.
This is a correctness test of an existing candidate. No new decoder
change, time estimate, workstation request or index.
