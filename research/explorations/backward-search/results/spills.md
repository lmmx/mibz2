# Register pressure in the search's hot loops (i3, both builds)

From `objdump -d -M intel` of `examples/bzgrep` at the i3 commit, default build
(`target/release`) and 32-byte-aligned build (`target/jcc/release`).

| loop | default | 32-byte-aligned |
|---|---|---|
| `Index::build` record loop (inlined into `Worker::block`, unrolled ×2) | 2 `rsp` operands a 2-record iteration, both `add DWORD PTR [rsp+rdx*4+0x1b8], …`: the 256-entry count table's own read-modify-write (the table lives on the stack by design) | the same 2 |
| `Index::rank_any` scan loop | 0 | 0 |

No spill: no register is stored to or reloaded from the stack inside either loop. The only
stack traffic is the table the loop exists to update, one access a record.
