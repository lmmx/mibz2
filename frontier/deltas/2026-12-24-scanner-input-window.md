claim: scanner-adaptive-seam-composed
by: claude-code
outcome: partial
evidence: research/composition-probes/scanner-input-window/README.md

# The scanner reads compressed input where it arrived

`BzReader::parallel` copied every 4 MiB input chunk into the scanner's window, on the one thread
that sets the time of a ten-thread Wikidata read on the i9. The November prototype that removed
the copy was refused because the workers were the limit then. They no longer are, so the idea is
rebuilt on master in a smaller form: chunks are read in place, a small seam covers a chunk
boundary, and the scanner's lookahead follows the recent blocks.

Exploratory, on a 4-vCPU VM with workers that discard their blocks so that the scanner sets the
time: 0.913 [0.891, 0.964] of master on 3,532 distinct Wikidata blocks, 0.954 [0.917, 0.977] on
Wikidata x1. With real workers at four threads the wall does not move. Peak memory was lower on
Wikidata and random. Outputs, and the errors of 150 damaged files, match the base.

The November verdict stands for its decoder. Nothing here is adoption evidence.

**Next:** independent exact-head review and full CI, then `bench-scanner-input-window-i9`. Merge
only on its ADMIT.
