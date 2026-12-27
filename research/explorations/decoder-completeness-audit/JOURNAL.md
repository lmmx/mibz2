# Evidence log · 2026-12-27 UTC

- 09:37 · Pinned origin/master b1ae85b5fc506e857441ca9871f6a59bf9b482ae (crate 0.5.38). Independent audit only. Frontend hold 3795cea1 records an intention, no proof. I use read-only snapshots of other work.
- 09:40 · Generated small streams directly from chosen columns. Python bz2 and both Rust whole-input APIs decode AB at origin 0 to AA. Rust decode_blocks accepts the nested block at [950,1126) as A inside a 27-byte-output stream. Different five-byte results share c9421a8c.
- 09:42 · Built LeanBwt on Lean 4.37.1 with pinned dependencies. Audit.any_sort and Audit.ranked checked with only propext, Classical.choice and Quot.sound. Compared the external 18-body Anneal receipt c0ead177 and mirror. No MIR replay attempted.
