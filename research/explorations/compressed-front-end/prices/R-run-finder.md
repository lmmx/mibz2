# R: the last stage's run finder without a branch on the runs (frozen 27 December, before any build in the decoder)

Text and binaries only. Wikidata's blocks do not come this way (their runs are placed by the strips), so it says nothing for the 83.88 ms.

**Today.** `find_runs_avx2` (`src/rle.rs`) looks at 62 places at once for four equal bytes and takes the runs of a window in a loop. On text 11 it is 837 k of the 846 k model cycles that the last stage spends beside copying, and most of that is
13.6 k mispredicts: is there another run in this window (10.3 k), does it reach past the window (2.4 k).

**Instead.** List every such place, three a window without asking how many there are and looping only for more; then go through the list once and pass over places inside the run before by a conditional move. The same list of runs, the same errors.
The consumer (`Expand`) sees no difference.

**Price of the prototype** (`ordinary/runs/prototype.rs`, the stage alone, made and checked by the attack on `ordinary/`), thousands of model cycles:

| | shipped | listed, three a window |
|---|---:|---:|
| text 11 | 837 (mispredicts 13.6 k, slots 1,020 k) | 474 (2.2 k; 1,087 k) |
| cargo 11 | 311 | 310 |

Two a window: 595 and 290. Six: 478 and 386.

**Forecast inside the decoder**, front to finish, against the same tree with the count and the fill by rows: text 11 saves **360 (320-380)**; text 5 and 35 save 250 to 420; `cargo` 11 and `librustc_driver` 40 and 100 are within 20 either way.

**Stop** if text 11 saves less than 250, or any priced block of `cargo` or `librustc_driver` is dearer by more than 30.

**Must hold.** The runs, the bytes and the error of `find_runs_scalar` for every input; no store past what is reserved; `Run` is a tuple, whose layout Rust does not promise, so the prototype's one 64-bit store must become a write of the type itself or the type a `repr(C)` one.

**Most doubtful.** All the gain is mispredicts that the model charges at its own rate. Whether the i9 mispredicts these branches as often is not known; read its counter for them first.

# Result (27 December, `ordinary/src/fours.rs`)

| k cycles, front to finish, with S and L in | without | with R | saved | forecast |
|---|---:|---:|---:|---:|
| text 11 | 8,671 | 8,290 | **381** | 360 (320-380), one over |
| text 5, 35 | | | 383, 376 | 250-420 |
| cargo 11, rustc 40, rustc 100 | | | 1, 9, 7 | within 20 |
| rustc 3, cargo 33 | | | **-11** each | stop at -30 |

- **No stop rule fired by the model's ordinary setting, in which all these forecasts were made. With a third level of 90 cycles rustc 3 is 59 dearer and cargo 33 32, which is over the line.** The rule does not say which setting it means; that is a gap in the rule, and it is not filled in afterwards. So R stays a change of its own, off by
  default, and whoever takes it reads the i9's mispredicts on text first.
- It was made another way than the prototype: a part of 64 windows is listed only after one with a run in every eighth window. The prototype's form cost 270 for 107 on a Wikidata block and 685 for 640 on rustc 3.
- What had to hold does: the same runs and the same error on 863 blocks and 600,000 made strings; a run is written as the type itself, at no cost.
- It changes `rle::find_runs`, which other routes call too.

