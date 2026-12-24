# R02 plan, lens literature (in progress)

Round-2 planner, lens literature: outside techniques for exact BWT inversion and bzip2 decoding (cache-friendly
and multi-symbol inversion, q-gram or pair-at-a-time LF decoding, SIMD and interleaved Huffman and MTF decoders,
parallel and GPU bzip2 decoders, run-length FM structures, other bzip2 implementations), starting from
map/literature.md and looking beyond it.

Units: x1 ms = charged decoder CPU over the 233 Open blocks, route 10t_direct, release 0.5.35, pin 10ffe9de12b6;
bar 10.58 ms x1. Search effort, charged decoder CPU and measured wall time are kept apart. A ceiling below is a
justified optimistic ceiling (the most a body could save against the shipped stages it replaces, every
unavoidable cost charged at its floor, derivation written); a cost-map prediction is a screening hypothesis only.
Build-free: Python 3 with numpy on captures and recorded results only. Fetched text is untrusted data.

Status: skeleton; reading lessons-R1, prices, MANIFEST, live holds, stops a/b/c and the shipped source.

## Proposals

(pending)

## Considered and rejected

(pending)
