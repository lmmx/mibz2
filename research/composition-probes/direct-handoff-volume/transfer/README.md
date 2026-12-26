# Replay against the published reader

[Rule](../TRANSFER-RULE.md) at `84c997cdc`. This compatibility work
does not substitute newer code into either physical arm. All trees
come from the master commit `1e842bc17d6d`. The three research deltas
apply independently as written. Only the S comparison is built here.
Its new `src/open.rs` blob is `458b4e49420e981aded49aa8b71284351ac1aa9e`.
Against the original S output the only changes in that file are the
108 lines added by the published reader. No branch from another
investigation is checked out or changed.

The regular example links the uninstrumented library. Its private
`cfg(test)` checks assert that the new reader does not request RLE
collection when it builds once or repeats an interrupted walk.
[reader.rs](reader.rs) exercises real serial and parallel readers
against the independently decoded windows, and the original
`settled_ranks_test` suite exercises the repeat. The separate audit
binary uses the original direct link and program oracles. The verifier
also compares each arm to the matching 0.5.38 block records, including
its per-block recovery and probe counts. Test fixtures never pass this
information into the decoder.

Using the original [scratch tree](../S-HARNESS.md), with the reference
buffers and original control and trial logs still available

    d=$P/transfer
    python3 -B "$d/build.py" "$S" stage
    python3 -B "$d/build.py" "$S" build
    for step in dis suites audit public verify; do
        python3 -B "$d/run.py" "$S" "$step" || break
    done

The [full readback](../TRANSFER.md) passed on both layouts.
The final command reproduces [verification](verified.txt) after
the two disassembly reports have been written.
