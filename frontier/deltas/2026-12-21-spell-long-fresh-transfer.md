claim: spell-long-fresh-transfer
by: claude-code
outcome: done
verdict: not-adopted
evidence: origin/evidence 95bdf4fa21a5269adb8fccba2d1bd019fabad0e4; spell-long-fresh/run-20261220T221947Z.tar.gz (sha256 2676acc973f71377…); receipts/bench-spell-long-fresh-i9/20261220T221942Z-043e951af30b/

# spell-inline-long does not transfer to decode_parallel's fresh buffers

`bench-spell-long-fresh-i9` ran on the i9 at master `043e951a` from 22:19Z on 20 December. It built the 0.5.34 pin `7adb4a0d` twice from one worktree, once with `spell-inline-long` and once without. Both builds ran `decode_parallel` at 10 threads, unrestricted, for 12 paired rounds.
- **Integrity:** the bundle's SHA-256 matches its sidecar. The machine-code check (PERFORMANCE-POLICY §4) confirmed parity before timing. `bench/spell_long_fresh.py judge` replays `verdict.txt` byte for byte.
- **Corpus source:** the distinct corpus was built from the pinned chunks now on bench-data (Benchmark data (distinct Wikidata) run 50676623168).

**Verdict: NO TRANSFER**, decided on Wikidata x4 alone, as registered (docs/journal/2026-12-20-spell-long-fresh-registration.md). Flag over default wall, with 95% interval:
- **Wikidata x4:** 0.9933 [0.9809, 1.0059], 250.6 to 249.0 ms, 3.35 to 3.37 GB/s.
- **Distinct-block corpus** (3,532 different blocks, 2.67 GB decoded): 0.9967 [0.9904, 1.0030].
- **Wikidata x1:** 0.9958 [0.9819, 1.0098].

The RSS ratios are 0.998 to 1.000. The registered prediction was NO TRANSFER at about 0.985. The class holds; the point estimate came out closer to 1 than predicted.

**Reading.** P6's gain stays specific to the in-memory reader's recycled-buffer route, where it is kept in the worker-kernel stack. On fresh buffers it is neutral, on x4 and equally on a corpus where no block repeats, so x4's 431 repeated blocks do not hide an effect. No proposal follows for the fresh-buffer default path. The claim closes.
