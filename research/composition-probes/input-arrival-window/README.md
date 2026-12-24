# What `BzReader::parallel` pays before its first input

Investigation `decoder-composition--input-arrival-window`, 24 December 2026.

## Rule for the confirming VM comparison (written before it ran)

Arms, both on the in-place input window (`claude/project-thread-2cx2br` at 53908716): `window`, and `both`, which adds this
investigation's `src/read.rs` (256 KiB first chunk, then 1 MiB, then 4 MiB; reading started before the decoder is planned).
Wikidata x1, 4 threads, 500 interleaved pairs of fresh processes, `compare.py`.

- **Go on to the i9** if the median paired wall ratio is at most 0.99 and its bootstrap 95% interval is below 1.
- **Otherwise stop**: the earlier first byte is recorded, and nothing is put forward for production.

## Result: STOP

500 pairs, `results/vm-confirm.txt`: median paired wall ratio **0.9899 [0.9816, 1.0025]**. The median meets the rule and the
interval does not, so the prototype is not put forward and no i9 run is asked for. It was not run again.

The first decoded bytes do arrive sooner: 1.56 ms after the call starts against 3.96 ms. Every run gave the same bytes.
Peak memory rose from 27.9 to 28.5 MB. The other inputs (`results/vm-exploratory.txt`, 40 pairs each) show no clear loss;
the text interval is below 1, the rest include 1.

## Where the time is

- On the i9 at 0.5.35, one Wikidata copy at ten threads takes 41.9 ms
  (`bench/release-scaling/2026-12-22-*-0.5.35`). Of that, 1.3 ms comes after the last byte is read.
- On the VM the scanner got its first input after 3.3 to 3.5 ms: about 1 ms planning and starting threads, then a 4 MiB read.
  With this patch it got it after about 1.1 ms, nearly all of it planning and starting threads.
- The scanner also spent about 3 ms a call copying later chunks into its window. That is the other peer's work,
  `scanner-adaptive-seam-composed`, and this patch needs it: an earlier short first chunk lost because the window was regrown.
- Starting the scanner before the workers made no visible difference to when it got its input, and was dropped.

## Scope

One shared 4-CPU VM at 4 threads (three workers), where the workers set the time. From about ten threads on the i9 the
scanner sets it, and an earlier start could count for more there; that is not measured. The claim is about whole-call time.
A caller who wants the first bytes sooner has a reason to use the patch that this rule did not test.

## Files

- `read.patch`: the `src/read.rs` change, against `claude/project-thread-2cx2br` at 53908716.
  With it applied, 12 library tests (`read::`, `parallel::unwind`) and `tests/read_api.rs` and `tests/reader_panic.rs` pass.
- `probe/`: one fresh decode; built with `trace` it prints the scanner's timeline. `compare.py`: the paired comparison.
