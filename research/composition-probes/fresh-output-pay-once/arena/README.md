# One pool of 2 KiB frames for queue chunks and tape pages

**Saved mid-check, 26 December.** From wave 3; its checkers have not reported. Read nothing here as settled.
A rank queue is already a chain of 2 KiB chunks and the page tape already a chain of pages. With tape pages of 2 KiB one last-in-first-out pool of frames can serve both, so a
tape is written over whichever queue or tape died last. `arena-prototype.patch` goes on top of `../proto/stage-pools-v2.patch` and `../proto/count/instrument-v2.patch`.
