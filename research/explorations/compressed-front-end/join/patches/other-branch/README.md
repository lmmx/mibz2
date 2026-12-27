The strip constructor (b2v9) and the page speller with it (LB64) of `research/composition-probes/strip-constructor-lb64-i9` at e332590763d, as patches against this campaign's base. Copies, so that the combined trees can be made again:

    python3 -B join/make.py TO --on join/patches/other-branch/b2v9.patch     # jb, a00b00d48272
    python3 -B join/make.py TO --on join/patches/other-branch/lb64.patch     # jl, 475e7ab314f2

LB64 does not build on Rust 1.80, with or without the join (41 errors in its own files: `sq_moment.rs`, `settled.rs`, `settled/fold.rs`, `settled/group.rs`). b2v9 does.
