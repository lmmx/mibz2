# Parallel whole-output assembly from borrowed input

Investigation `decoder-composition--whole-pool-parallel-copy`. The experiment asks whether
the existing parallel copiers can deliver the measured whole-block pool's advantage as one
ordinary owned `Vec<u8>`, including the cost of allocation, final shrinking, dispatch, checks,
joining and any fallback. The control is shipping `decode_parallel` on
`a17830b731fa80436a289085ddf49e9849e1b2a2`, including the compact handover in #3399. This is
a research branch. It changes no installed API or default.

## Evidence and hypothesis

The two earlier whole-output pool verdicts remain BLOCK. In particular,
[the #3340 readback](../../../frontier/deltas/2026-12-14-pool-adaptive-dispatch-readback.md)
shows why a size gate alone fails. Even above 8 MiB of compressed input the text ×8
costs 1.13–1.14 times the stream path at 10/20 threads. The single helper and reader
also constrained the older whole-output cell. The
[parallel copier screen](../../../frontier/deltas/2026-12-14-whole-output-parallel-placement-readback.md)
subsequently cut the 10-thread Wikidata API call to 51.8 ms. The
[whole-block lending experiment](../pool-lent-bzreader/README.md) found a separate pool
opportunity when the caller can consume in place. Neither measures this composition.
The December 8 ideal matrix is stale and its delivered-output factor used another contract.

The dispatch hypothesis is that independent block workers repay discovery and per-worker
Huffman state when many jobs are present per compressed byte. The scanner hands off many
blocks in that regime. Preserve the 8 MiB minimum from #3340 and require at least one
candidate per pool worker in a 512 KiB sample, taken as 16 equally spaced 32 KiB slices.
At the minimum size this projects at least 16 jobs per worker, four admission windows,
amortising startup and giving the decoder a chance to overlap the copiers. Keep the
shipping unpinned i9 predicate, nine workers from ten threads. No source filename,
expected output size or external index participates in dispatch. Sampling does not
establish a valid block or stream. The real finder and exact production chain must do so.

## Frozen development rule, before candidate data on 15 December 2026

* The previous measured lending gain supplies the oracle for trying a paid assembly.
  Test one architecture and at most one concrete repair of its dominant cost within 95
  active minutes, ending no later than 11:46 UTC. No aggregate feedback to tune a new
  gate. No timing result from the shared VM can establish or veto an i9 speedup.
* Test the actual worker and assembly bodies, including the compact symbols, with the
  route forced in tests independently of hardware. Require byte and error equality to
  the control on mixed-level and concatenated streams, truncations, corrupt headers,
  block and combined CRCs, trailing bytes, false candidates, empty members, long runs,
  epoch and copier boundaries. Test a bounded metadata fallback and pinned, forced,
  small, sparse and below-threshold refusals. Reject any mismatch, deadlock or unbounded
  growth, repair before further work. No new unsafe code.
* Check dispatch without tuning on the registered Wikidata file and an independent
  concatenated text ×8 guard (the old above-gate loss), plus synthetic high and low
  candidate densities. Include all measured selection costs and preserve refusal paths.
  A miss on the target is a recorded failed prediction. Correctness tests may generate
  additional inputs. Use the VM for build, differential, release-harness parity and
  smoke checks only, without speed claims.
* Proceed to a frozen paired physical transfer screen on success. One pin, up to 2400
  registered workstation seconds, no unreviewed execution or repeat. Preserve the
  release priority and exact-head sign-off. A screen pass calls for the normal production
  ownership and gates. No research branch alone authorises a default change.
