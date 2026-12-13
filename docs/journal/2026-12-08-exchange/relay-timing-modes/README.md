# Sync barrier and continuous exchange

![Four timelines compare two and three seats in both modes. Solid bars are initial work, striped bars are peer-response work, dots are commits, and dotted lines indicate idle time. With two seats the timings shown are identical. With three seats, the fast seat can respond to the middle seat before the slow seat publishes only in continuous exchange.](relay-timing-two-and-three-seats.png)

These are illustrative schedules, not timings of any harness. The same initial work and first publications are used for both modes within each seat count.

- **Two seats:** B publishes at minute 4. A finishes its own work at minute 10, then folds in B's result and publishes at minute 12. B has no new work until A publishes, so the two modes look the same in this example.
- **Three seats:** C publishes at minute 2. A pauses its initial work to take in C's result, then resumes. B responds to C and publishes at minute 6. A folds in B's result before publishing at minute 14. C already has something to respond to at minute 6. With a sync barrier it reads B but waits for the round to close; with continuous exchange it can start that response while A is still working.
- **The difference:** The barrier gates the next round, not publication within the current one. Continuous exchange allows eligible work to start sooner, but does not create work simply because a seat has finished.

## Reproduce

Run from this directory with Python 3 and Matplotlib 3.10.8:

```sh
python -m pip install matplotlib==3.10.8
python plot-relay-timing.py
```

The figure is drawn directly from the fixed intervals and dependencies in [the script](plot-relay-timing.py). It is not an image-generation result. The archived PNG was reproduced byte for byte with SHA-256 `e3e86295b6c752e368d94f4d848c5bac86025873551e93d267ca9d1aa7b99638`. Font and rendering-library versions may change the bytes on another system.

[Two-mode implementation prompt](seat-c-prompt.md) (historical handoff, not a live relay instruction) · [Earlier analysis of published turns](../relay-turn-analysis/README.md)
