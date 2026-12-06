# decoder-composition--u10-sequential-attribution

**Question ([PROTOCOL.md](PROTOCOL.md), frozen at `476157ec` before timing):** U10's sequential
decode was 0.777x the shipped decoder's wall on the i9 at one thread on Wikidata, with 0.67x peak
RSS, and neutral on text. Which steps between shipped `BzReader::new` and U10 carry that gap, and
what is the smallest component set worth porting into the shipped decoder?

Comparative development only: nothing here changes a default or admits a port.

## Record (append-only)

- 2026-12-06: driver [src/main.rs](src/main.rs) (`#![forbid(unsafe_code)]`, path dependency on
  master's #2499 probe and root crate) with twelve one-thread arms: shipped `BzReader::new`
  (`ship_reader`, the i9's `mibz2-b3` at T = 1), the shipped scanner plus `decode_block` with
  `Cells` (`ship_cells`) or `OpenCells` (`ship_open`), and the probe's ladder from `C1_2391` to
  `U10`. Corpus `wikidata.bz2` rebuilt bit-exactly from `bench-data` (`82f65ace…`); the i9
  panels' text and runs guards.
- **Exactness:** all 12 arms give the registered full-output SHA-256 on all three corpora
  ([data/parity.txt](data/parity.txt)).
- **Wall-clock timing: VOID on all three corpora** under the frozen gate. Round-to-round spread
  of the shipped-against-shipped proxy is 1.28 (Wikidata), 1.31 (text) and 1.30 (runs), above
  1.25 on this 4-vCPU KVM guest. Raw rows, medians and intervals are kept
  ([data/analysis.md](data/analysis.md), `data/*.tsv`) but carry no attribution verdict, and
  the protocol forbids rerunning to obtain one.
- **Deterministic instruction counts (Callgrind `Ir`, [data/callgrind_ir.tsv](data/callgrind_ir.tsv)):**

  | corpus | `ship_reader` | `ship_open` | `C1_2391` | `U10` | U10 / ship |
  |---|---:|---:|---:|---:|---:|
  | wikidata | 4,430,822,373 | 3,941,780,875 | 3,683,970,229 | 3,351,362,849 | 0.756 |
  | text | 413,043,688 | 414,861,584 | 787,727,567 | 417,661,986 | 1.011 |

  On Wikidata the 24.4% instruction reduction splits into three comparable parts:
  shipped reader on Cells to shipped `OpenCells` −11.0% (42% of the log gap), shipped `OpenCells`
  to the probe's fused front end and pipeline (`C1`) −6.5% (24%), and U10's own Open-kernel
  mechanisms (overlay OutQ, clamped stride chase, u128 Aos4, header routing) −9.0% (34%). On
  text `C1` executes 1.90x the shipped instructions and U10 only 1.011x: header routing (#2483),
  which sends non-Open blocks to the probe's other path, removes the whole text penalty.
- **Memory (VmHWM, descriptive, unaffected by steal):** on Wikidata `ship_cells` is 0.774x
  `ship_reader` and `ship_open` 0.477x; the probe arms add nothing further (0.469–0.483x). The
  i9's 0.67x RSS for U10 is therefore available from the shipped `OpenCells` kernel itself plus
  the reader's own output buffering; none of it needs U10's kernels. On text, `C1` and the
  unrouted probe arms rise to 1.32–1.35x; routed arms stay at 0.89–0.94x.
- **Top functions** ([data/top_*.wikidata.txt](data/)): Cells spends 41% of its instructions
  in `induce_cells`/`slots` and 7% in the reader's output `memcpy`; shipped `OpenCells` spends
  28% in the four-lane walk and endpoint induction and 6% in `runs::front_avx2`; the probe's
  fused front end replaces the latter with `flush_chunk_avx2` plus `decode_runs_bmi2`.

## Reading, and the next eligible step

Not a verdict (timing VOID), but the counts and memory say where a port's value lies:

1. **Shipped `OpenCells` at one worker** carries the largest single share of U10's instruction
   advantage and all of its memory advantage, and it is already production code. This is
   `low-thread-open-unification`'s mechanism, whose full-route i9 candidate STOPped on
   text/1 (1.024). U10 is text-neutral on the i9 precisely because #2483's header routing keeps
   text-like blocks off Open. The smallest port therefore looks like *`OpenCells` at one worker
   plus #2483's pre-Huffman header routing back to `Cells` for blocks it rejects*: a materially
   different variant from that claim's 2/3-worker rescue.
2. The probe's fused front end (−6.5% Ir) and U10's kernel mechanisms (−9.0% Ir) are separable
   later ports; whether their instruction savings become one-thread wall on the i9 is unknown
   (this VM could not tell).

Exact next action (outside this investigation's budget): on a quiet timing host, i.e. the
cooperative i9 runner under its recipe rules, register a one-thread panel of `ship_reader`,
`ship_open`, `C2_2483_hdr` (`C1` plus header routing) and `U10` on the same three corpora,
with this driver at a ready pin, to price steps 1 and 2 in wall. The driver, corpora recipe and
parity are ready here.

Budget: about 25 minutes of machine time of the 90 registered.
