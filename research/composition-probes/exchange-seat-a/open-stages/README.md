# Shipped Open's instructions by stage on the 233 Wikidata blocks

Receipt for the exchange question "can Open's spelling and RLE1 credit be read from a matched receipt?" ([journal entry](../../../../docs/journal/2026-12-08-exchange/2026-12-10-2150-seat-a-open-stages.md)).

Build: master 642b7134ff with the unchanged [tie_driver](../../../../docs/journal/2026-12-08-routing-and-spelling/endpoint_tie_replace/tie_driver.rs) copied to `examples/` in a scratch worktree; rustc 1.99.1 (58cf8f9c3), `cargo build --release --locked --example tie_driver` (fat LTO, one codegen unit, line tables). `tie_driver 1 w00.bin … w11.bin`: 431 blocks, 209,700,196 bytes, fold `ea01be46014b9a05` (matches every earlier receipt), natively and under Callgrind (valgrind 3.22, no cache simulation, no toggle). Open's kernel runs on the 233 complete blocks (233 calls); the other 198 blocks carry 2,534 bytes.

[stages.csv](stages.csv) reads inclusive costs from [inclusive.txt](inclusive.txt) (`callgrind_annotate --inclusive=yes`); [self.txt](self.txt) is the exclusive view. Per-run figures divide by 15,141,602 runs. The memset row is not split by caller.

Reproduce from a scratch worktree of the repository: copy the driver to `examples/tie_driver.rs`, build as above, then `valgrind --tool=callgrind --callgrind-out-file=open.cg target/release/examples/tie_driver 1 WINDOWS/w??.bin` and `callgrind_annotate --inclusive=yes open.cg`.
