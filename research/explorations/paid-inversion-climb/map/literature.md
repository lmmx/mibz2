# External literature and practice on fast exact BWT inversion, mapped onto Open

Literature lens of `explore--paid-inversion-climb`. Internal worker of the principal's lease: no builds, no
census tools, no timing. Repository at `cee157cf` (2026-12-24T15:45Z). All map files cited are in this
directory as of 15:13 to 15:36Z.

**Labels used below:**
- *measured*: a number from a repository record, cited by file and line.
- *external*: a claim from a paper, code or blog, with its URL in §8.
- *derived*: my arithmetic on those numbers. It is a screening price, not evidence.

`Lnnn` means `frontier/dead-ends.tsv` line nnn, which is also the numbering `stops-*.md` uses.

## 0. Verdict

1. **No external mechanism has a credible paid ceiling above the bar** (10.58 ms x1, `README.md:14`). Every classic
   idea maps onto a mechanism this repository already built, priced or measured:
   - Kärkkäinen–Puglisi copy;
   - the KKP super-alphabet, parts and precopy;
   - move structures, balancing and length capping;
   - φ and the toehold lemma;
   - list ranking, sorted frontiers and SIMD gathers;
   - pointer doubling;
   - libsais 2.12's chains.

   The best external inverter, libsais 2.12.3, runs at **1.090x** Open's kernel on the 233 Open blocks
   (744.444 against 682.774 ms; 3.5501 against 3.2560 ns/B; `docs/journal/2026-12-21-primitive-catalogue.md:74-75`).
2. **The literature works in the wrong regime for this data.** Run-length (r-index, move structure,
   RLBWT-to-LZ77) methods pay off at n/r in the hundreds to thousands, on genome collections. Wikidata has:
   - n/r = 12.8 to 13.9, depending on whether capped records (16,320,934) or maximal runs (about 15.1M) are counted;
   - Open's retained set m = 26,567,581 = **0.127 n**, which is already below:
     - the 2r = 30.3 to 32.6M phrases of the BWT's bidirectional macro scheme;
     - the 14,438,638 translation intervals of Open's own induced map (0.5435 m;
       `permutation-product-probes/return-bands-balanced/data/summary.txt:1-2`).
3. **10 GB/s is out of reach for any single literature transplant.** It needs an x1 cut of 135.0 to 161.5 ms
   (`map/prices.md:26`). Modelled throughput with a whole stage free (`prices.md:30`):

   | made free | modelled |
   |---|---:|
   | constructor | 7.51 GB/s |
   | consumer | 7.71 GB/s |
   | whole inversion | 11.39 GB/s |

   The remaining budget is 1.1 to 1.8 ns per retained row for construction and consumption together
   (`prices.md:35`). Today's consumer pieces alone cost about **2.73 ns a row** (*derived*: chase 1.10, inline
   copy 0.52, LONG share 0.61, wire 0.50). Reaching 10 GB/s needs about 3 to 4x fewer visits with
   near-free construction: a longer-phrase parse. The literature gives no affordable way to get one from a BWT.
4. **The one large oracle, LZ77 copies, has no literature constructor.** The free oracle is worth 96.2 ms net;
   a constructor must cost under 85.7 ms (`synth-operation-holes/README.md:96,136`). The literature fails it two
   ways:
   - **Too dear.** Its RLBWT-to-LZ77 constructors need about 5.0e9 (n log r) to 1.2e10 (r log² n) elementary
     operations (*derived*), at least 10x over the cap.
   - **Wrong output.** They yield text positions, while the tour needs **ranks at phrase ends**
     (`README.md:97-98,135`).

   LZ-End, newly priced here, does not fix the resume. It aligns copy *sources* with phrase ends, but the tour
   needs the *target's* rank, and that is not a translation of the source's (§3 D5).
5. **Genuinely new to the repository**, each priced in §4:
   - LZ-End;
   - RLBWT-to-LZ77 constructors as constructors for the LZ77 hole;
   - patched leaky tunnels;
   - reportable shortcuts and "More RLBWT tricks";
   - FSST-style table spelling;
   - bzip3, lbzip2-rs and the cbloom 2021 multi-stream inverter.

   All but one are below the bar or impossible. The exception is the one scheduling idea new here:
   **two-block AMAC-interleaved induction**. Its optimistic bound is 13.3 ms, with about 1.7 ms expected. It is a
   scheduling transform, not an algorithmic breakthrough, and its main risk (two 121 KiB arenas on a 256 KiB L2)
   can be checked without timing.
6. **Practice holds no hidden inversion trick.**
   - lbzip2-rs decodes at 112 MB/s on one thread, about **5.3x** slower per thread than mibz2's whole call
     (*derived* 8.93 against 1.68 ns/B).
   - libbz2-rs-sys is a c2rust port, with one row showing about 4.5% fewer cycles than C.
   - bzip3 decompresses at 23 MiB/s a thread and is context-mixing bound; its inversion is libsais.
   - cbloom's 2021 inverter combines encoder-sent segment starts, 8 streams, LF2/LF4 and large pages, which
     map onto lanes, doubling and THP, all tried. Its best figure is 28 cycles a byte on 10 to 16 MB blocks.
   - GPU and PRAM inverters reduce to list ranking or multi-start chains. Patel et al. 2012 is 2.45x faster than
     bzip2's own reverse BWT.

## 1. Price base used here

| quantity | value | source |
|---|---|---|
| whole call, x1 CPU, direct route | 352.677 ms; bar 10.580 ms | `prices.md:20-21`, `README.md:14` |
| stage ms x1 | scan+Huffman 41.586, MTF 32.537, Pass 1 34.534, arena 9.819, eliminate 32.666, seal 10.766, wire 13.312, chase 42.644, spell+check 127.829 | `prices.md:476-478` |
| floors on any `Links -> Output` body | 61.28 ms (first touch 41.34, CRC 12.75, stores 3.56, RLE1 3.63) | `prices.md:404-412` |
| chase, current | about 1.10 ns a hop on direct, about 29.2 ms x1 (table 1.605 ns, 42.64 ms is stale) | `prices.md:120-123` |
| spelling split | first touch 41.34, LONG 16.10 (1,707,792 x 9.43 ns), rows 54.01 (2.033 ns a row) | `prices.md:98-102` |
| unexplained spelling CPU | about 29.2 ms x1 | `prices.md:104-106` |
| counts x1 (233 Open blocks) | n 209,697,662; records r 16,320,934; m 26,567,581 (7.89 B a visit); strips 755,021; steps 2,668,970; bands 827,858; long spells 1,707,792; pages 115,382 | `stops-a.md:20-21` |
| induced-map translation intervals | B = 14,438,638 = 0.5435 m (ff/vis 0.2126 when walked) | `return-bands-balanced/data/summary.txt:1-2` |
| LZ77 phrases | mean 42.5 B, so z is about 4.93M = 0.186 m (*derived*) | `synth-operation-holes/README.md:94` |
| link tables | mean 445 KiB a block (255 to 906), against the i9's 256 KiB L2 | `prices.md:430-431` |
| primitives (i9, ns; 1T / 10T) | 8-lane hop, L1 hit: 0.60 / 0.67; L2: 1.15 / 1.33; L3: 4.05 / 4.45 | `prices.md:162-164` |
| | `word_copy_le16` 0.48 / 0.52 | `prices.md:165` |
| | `elim_step_l2_prod` 5.7 / 6.19, `put_inline_le16` 5.13 / 5.55 | `prices.md:170,173` |
| | `chase_k4` 0.450; `chase_k8_gather` 0.951; `rank512` 5.068 | `prices.md:213,220` |
| independent-gather floor | 0.76 to 1.2 ns a row | `prices.md:450` (L135) |
| list ranking at m = 116,600 (VM) | chase-4 5.03, sort floor 12.19, Wyllie 44.26, ISR 75.21 ns a row | `frontier/atlas/products/2026-12-07-sort-gather-vs-chase-prescreen.md:45,57` |

*Derived:*
- non-floor inversion pool 210.29 ms = 7.92 ns a retained row = 1.00 ns an output byte (`prices.md:34`);
- whole call 1.68 ns/B, 8.2 cycles/B at 4.881 GHz, 595 MB/s a thread-equivalent;
- KKP's precopy parameter s = sqrt(n/r) = 3.6 to 3.7.

## 2. Rosetta: literature terms in Open's vocabulary

| literature | Open | count x1 / note |
|---|---|---|
| T-vector `tt[i] = byte \| next << 8` (Seward) | link `(code << bits) \| target`, bits 17 or 18, on retained rows only | m = 26.57M links |
| s-run / tunnel / translation interval of LF | thick strip (L-run over `LIMIT = 16` rows), eliminated (`src/open.rs:9-15`) | 755,021 strips |
| sampled or induced subsystem | retained rows (thin runs plus the mark) | m = 0.127 n |
| super-alphabet, q-gram symbol | return word, held as an SLP (`join`, `power` by squaring; `src/open/endpoint.rs:388-401`) | 7.89 B a visit; 6.4% LONG |
| move-structure row | `Band(u64)`: 20-bit source end, 20-bit destination, 24-bit code (`src/open.rs:79-101`) | 827,858 sealed bands; 14.44M translation pieces in rank space |
| multiple starting points, chains with marks | 96 anchored segments, 12-lane const-BITS chase (`src/open/out_tail_tour.rs:1606`) | lane drain 26.8% idle (L271) |
| chunked output with links and a stitch | 256-code u16 pages written backward from n, then spelled forward | 115,382 pages; 30.65% evacuated |
| dictionary decoding (LZ78/FSST) | `spell_codes_until_long`: two codes per u32 read, 16-B slot plus width, overlapping stores (`out_tail_tour.rs:297-378`) | 0.52 ns a word |
| Rauzy–Veech induction, Zorich acceleration | `eliminate` over the strip/gap interval exchange (`endpoint.rs:416-476`) | 2.67M steps, 136.1 Ir a step (L192) |
| LZ77-type parse | first-occurrence copying is "an LZ77-type parse of the decoded text, obtained free with acquisition", compared there with Policriti–Prezza; its copies are a few bytes long (`docs/journal/2026-12-08-routing-and-spelling/README.md:2556`) | z / m = 0.186 for real LZ77 |

## 3. Idea by idea

Columns: mechanism; asymptotics and constants; record in this repository; optimistic x1 ceiling on the direct
route, after floors.

### A. Cache-friendly sequential inversion

**A1. Seward T-vector, bzip2 "fast" and "small" modes; Lauther–Lukovszki space-efficient backtransformation.**
- **Mechanism:** one dependent load per output byte. Small mode uses 2.5 B a row plus a binary search into F.
- **Cost:** O(n) dependent loads.
- **Record:** Open is the generalisation: one link per *retained* row, and a code in place of the byte.
- **Ceiling:** 0.

**A2. Kärkkäinen & Puglisi, CCP 2011 ("cache-friendly").**
- **Mechanism (*external*):** chains with L[j] = L[j+1] give next(j+1) = next(j) + 1. They store (k, i, ℓ) in
  T[j], T[j+1] and T[k], mark j+1, and need 6n bytes.
- **Speed (*external*):** copy beats mtl by 1.0 to 1.4x, and by 1.8x on doubled English (3.0 GHz Xeon, 50 to
  200 MB).
- **Record (*measured*):**
  - forward chains copied 31.5% of Wikidata and still ran **+18.0% (1T), +6.0% (4T)**: "the steps a forward chain
    skips are the cheap ones" (`docs/journal/2026-10-27-precopy-forward-chains.md:10,47`);
  - twins, the followable form in rank space, STOP (L283).
- **Ceiling:** at most 0.

**A3. Kärkkäinen, Kempa & Puglisi, DCC 2012 ("Slashing the time for BWT inversion").**
- **Mechanism (*external*):**
  - mtl-sa: LL[2i] = L[i], LL[2i+1] = L[LF[i]], with LF2 built by a pair counting sort;
  - p = 8 parts with stored end positions, a 31 to 60% cut;
  - both together, 57 to 75% (2.3 to 4x);
  - precopy: s-runs from LCS, Lemma 8 (LF^k[j] = LF^k[i] + (j − i) for k ≤ s), O(n/s + rs + n/B) misses,
    O(sqrt(rn)) at s = sqrt(n/r).
- **Record (*measured*):**
  - #29 LF² gather: +9.3% / +20.7% (`docs/journal/2026-10-27-literature-reading.md:20`);
  - #30 backward Precopy: +118% (`:21`);
  - faithful libsais ψ² port: +40.6% (1T) / +24.3% (4T) on Wikidata (`docs/journal/2026-10-27-pair-walk.md:3-12`);
  - parts are Open's 96 anchors.
- **Precopy on this data (*derived*):** s = sqrt(n/r) = 3.6, so the miss bound buys nothing.
- **Ceiling:** 0.

**A4. libsais 2.12.0 to 2.12.3 cyclic unbwt (October to November 2026).**
- **Mechanism (*external*, `libsais.c`, CHANGES):**
  - biPSI, two symbols a step;
  - `fastbits[p >> shift]` (`UNBWT_FASTBITS` 17) plus a bucket2 scan;
  - `UNBWT_CHAINS` 24 (128 when large) chains with high-bit marks (min(n >> 8, 4096));
  - 16,320-B chunks, stitched;
  - decode_12/16 multi-stream variants;
  - `RUN_LANES` 16 in the build.

  That is 0.5 n dependent steps, against Open's 0.127 n visits.
- **Record (*measured*):**
  - **1.090x** Open on the 233 blocks, VM (`primitive-catalogue.md:74-75`);
  - `RUN_LANES` shipped long ago (#32, −16%; `pair-walk.md:21-22`).
- **Ceiling:** negative, about −19 ms if the harness kernel matches the 210 ms pool (*derived*).

**A5. cbloom, "Faster inverse BWT" (March 2021).**
- **Mechanism (*external*):**
  - T streams, with segment starts and EOF *sent by the encoder*;
  - LL/LF2 pairs and LF4, packed in one struct;
  - `MEM_LARGE_PAGES`.
- **Speed (*external*), i7-3770 at 3.403 GHz, 10 to 16 MB blocks:**

  | variant | cycles a byte |
  |---|---:|
  | 1x1 | about 300 |
  | 1x8 | 73 |
  | 4x8 (LF4) | 36 |
  | 4x8, large pages | 28.2 (enwik7) |
- **Record:**
  - streams are lanes;
  - LF2/LF4 is doubling (L26, L135, L145);
  - large pages: L52 STOP, L197 STOP; owned huge pages gave VM x4 0.875 but failed the fragmentation gate
    (`prices.md:448`);
  - encoder starts are not in .bz2.
- **Ceiling:** 0.

**A6. Other bzip2-family decoders.**
- **External figures:**
  - lbzip2 (C) and pbzip2 decode blocks in parallel threads with the classic walk.
  - lbzip2-rs 0.5.3: one-thread library decode 112 MB/s, against C libbz2 80 and C lbzip2 103. It finds
    boundaries with "~500 bytes per split" forward scans, and its Huffman tables fit L1.
  - libbz2-rs-sys: a c2rust port; one decompression row shows about 4.5% fewer cycles than C.
  - bzip3: libsais unbwt plus LZP and context mixing; 23 MiB/s decompression a thread, context-mixing bound.
  - 7-Zip's BZip2Decoder: multi-threaded blocks.
- **Record:** lbzip2 and pbzip2 are cited as comparators (270 and 40 files). bzip3 has no hits.
- **Ceiling:** 0. No new inversion mechanism, and every one is slower per thread (*derived*: lbzip2-rs 8.93
  against mibz2's 1.68 ns/B whole call, 5.3x).

### B. Super-alphabets, doubling and shortcuts

**B1. q-gram or super-alphabet inversion** (KKP k = 2, libsais bigrams, cbloom dwords). Open's return words are
a variable-length super-alphabet already: 7.89 B a visit, LONG words of 16 B or more on 6.4% of visits.
Subsumed. **Ceiling 0.**

**B2. Prefix doubling or pointer jumping on LF or the tour (LF², LF⁴).**
- **Cost (*derived*):** a round is at least m independent gathers at 0.76 to 1.2 ns a row, so **20.2 to 31.9 ms**.
  It can at most halve the chase, saving **14.6 to 21.3 ms** (of 29.2 to 42.6). Net **−17.3 to +1.1 ms** before
  the larger records and longer words. Each further round repeats the arithmetic on a smaller saving.
- **Record (*measured*):**
  - packed-pair-walk-l3: ceilings 0.81 to 0.84 against paid 1.76 to 4.57x (L135, `prices.md:450`);
  - word-capped labelled doubling: 4.9 to 5.8 ns a row a round; "a constructor must be sublinear in m or fused"
    (L26);
  - piecewise pair composition: 1.90 rows per affine piece against 6.1 needed (L145).
- **Verdict:** STOP at the cost bound.

**B3. Kempa, SODA 2019 (arXiv 1712.04886).**
- **Mechanism (*external*):** BWT, PLCP and LZ77 from the text in O(n/log_σ n + r polylog n), using LF-shortcuts
  over SA blocks in O(τ log n) (`docs/journal/2026-11-24-algorithm-level/external/packed-inversion-sweep.md:51`).
- **Cost (*derived*):** r log n alone is 4.5e8 operations, about the whole 210 ms pool. It also starts from the
  text, which the decoder lacks.
- **Verdict:** STOP.

**B4. Gagie, "Reportable shortcuts with RLBWTs" (arXiv 2609.06596 v3).** New to the repository (only in
`docs/journal/2026-10-27-bwt-inversion-literature/works.csv`).
- **Mechanism (*external*):** (α, β) shortcuts for backward search. β ranges over length-ℓ windows of a known
  reference R, starting at multiples of ℓ. A search that meets m windows takes O(log m + m/2^τ) shortcuts.
- **Cost and speed (*external*):** 86% / 32% more space; 1.6 to 4.2x faster pattern search.
- **Why it does not apply:** inversion has no known reference, and a window's text position is the output
  itself.
- **Ceiling:** 0.

**B5. Move doubling and band squaring.**
- **Record:** move-doubling-band-walk: prebuilt walkers beat M1 (`composition-probes/move-doubling-band-walk/README.md:20`),
  but M1 alone costs 216.7 ms, 83 to 97% of OpenCells' whole C+E, and full paid C is 3,078 to 7,949 ms (`README.md:21`;
  OpenCells C+E 224 to 262 ms, `findings.tsv:6`): 12 to 30x.
- **Ceiling:** negative.

### C. Run-length structures

**C1. Move structure (Nishimoto & Tabei, ICALP 2021) with d-balancing.**
- **Mechanism (*external*):** O(r) intervals; split any interval whose image spans more than 2d input intervals;
  O(1) LF.
- **Record (*measured*):**
  - d = 2 balancing gives +26.3% bands. Even the prebuilt k = 16 consumer alone (E) is 1.27 to 1.31x Open's entire
    paid C+E, and building B1 to B8 alone takes 1,553.6 to 2,566 ms against Open's whole 235.7 to 311.5 ms
    (`composition-probes/move-pointer-band-squaring/README.md:17,19-21`);
  - derived-column move structure: 1.273x / 1.274x warm (L117);
  - bands track L-runs, B = 0.83 to 0.98 r (L94);
  - Open's own induced map has B = 14,438,638 intervals at 16 B each, 231.0 MB, against 106 MB of 4-B links
    (`return-bands-balanced/data/summary.txt:1-2`).
- **Why it loses:** with 1.84 rows an interval, per-interval records cost more than per-row links.
- **Ceiling:** negative.

**C2. Length capping (Brown & Langmead, SEA 2026, arXiv 2602.11029 v4, the Orbit library).**
- **Mechanism (*external*):** amortised O(1) query over a full single-cycle traversal; O(r) construction and
  working space; an LF representation at least about 40% smaller.
- **Record (*measured*, `docs/journal/2026-10-27-move-structure-walk.md:3-9`):** built in October. As one chain it
  is −59 to −63% against the plain chain; as a 32-lane room walk it is **+90 to +108%**.
- **Cost (*derived*):** a move-structure inversion takes n steps: 140.5 ms at even the L1 8-lane hop price
  (0.67 ns), against Open's whole chase of 29.2 to 42.6 ms.
- **Verdict:** STOP.

**C3. "RLBWT tricks" (Brown, Gagie & Rossi, SEA 2022).**
- **Mechanism (*external*):** carry (run, offset) as walk state; drop fields; rebuild by prefix sums.
- **Record:** read in October (`docs/journal/2026-10-29-literature-study/04-rlbwt-tricks-research.md`); the band
  index already rides in the walk state (L117).
- **Ceiling:** 0.

**C4. r-index LF by predecessor on run heads; run-length FM-index decoding (Mäkinen–Navarro RLFM).**
- **Cost (*measured*):** a predecessor or rank query per step, `rank512` 5.068 ns or `rank_wavefront_op` 3.7 to
  5.2 ns, against a 0.98 to 1.10 ns link hop. That is at least 4.6x a step, over n steps.
- **Record:** the destination-first run-space tour is 1.77x / 3.52x, and breaking even needs a hop under
  0.38 ns (L241).
- **Verdict:** STOP.

**C5. Movi (Zakeri et al., iScience 2024; Movi 2, 2025).**
- **Mechanism (*external*):** a move structure walked with software prefetch over many concurrent queries.
- **Record:** this is the 12-lane chase. Chase prefetch under spelling breaks even only at about 1.9 ns a hop
  beyond L2-resident links, while the i9's chase is about 0.98 ns a hop (L275).
- **Ceiling:** at most L242's all-L1 prize, 17.5 ms, which needs working sets of 32 KiB or less against 255 to
  906 KiB link tables. Unreachable.

**C6. Gagie, "More RLBWT tricks" (arXiv 2609.40299 v6).** New to the repository.
- **Content (*external*):** Boyer–Moore–Li MEM finding, two-level indexing, locating from the parse; 2 to 3x
  from latency hiding.
- **Why it does not apply:** no inversion content; the latency hiding is the lanes.
- **Ceiling:** 0.

### D. Copy-based decoding

**D1. φ, inverse φ, PLCP and the toehold lemma (Gagie, Navarro & Prezza, JACM 2020).**
- **Mechanism (*external*):** the BWT induces a bidirectional macro scheme of at most 2r phrases.
- **Why it loses (*derived*):** 2r = 30.3 to 32.6M is more than m = 26.57M. The scheme is a *worse* parse than
  the tour before any resolution cost.
- **Record (*measured*):**
  - free certificate 0.155 n, with the route at 0.276 n against a frozen 0.25 n (L119);
  - budget 0.424 a sample against 1.68 to 1.87 paid (L134);
  - 0.159 n against OpenCells' 0.130 n, with a floor of 0.072 n (L141);
  - κ = 0.637 (L142).
- **Verdict:** STOP.

**D2. Precopy, KP copy and twins** (A2, A3).
- **Record (*measured*, `synth-operation-holes/README.md:109-113,127-129`):**
  - the full-row adjacency oracle, which no decoder can follow, leaves 0.686 of link reads and 0.624 of
    spellings;
  - twins leave 0.712 to 0.760;
  - 16.5M of 26.6M adjacent pairs break;
  - bookkeeping runs **3.213x**, adding 71.7 ms against 17.6 allowed.

**D3. Tunnelling (Baier, CPM 2018) and patched leaky tunnels (Bonizzoni, Cozzi, Gagie, Gao & Groot Koerkamp,
arXiv 2608.01387, August 2026).** New as a priced mechanism; before this only cited in `works.csv`.
- **Mechanism (*external*):** tunnels are planned by the encoder, which rewrites the BWT, so .bz2 cannot carry
  them. On the decoder side a tunnel is a run of twins. Patching leaks extends coverage toward full-row
  adjacency at the price of exception records.
- **Ceiling (*derived*):** at most 0.314 of the chase (9.2 to 13.4 ms) plus 0.376 of spelling rows (20.3 ms),
  so **29.5 to 33.7 ms** before bookkeeping. Twins' measured bookkeeping alone is 71.7 ms.
- **Verdict:** negative; STOP.

**D4. LZ77 from the BWT or RLBWT, as the constructor for #4010's LZ77 hole.**
- **Papers (*external*):**
  - Policriti & Prezza, Algorithmica 2018: O(n log r) time, O(r) space;
  - Ohno et al., JDA 2018: online RLBWT and LZ77;
  - Kempa 2019: see B3.
- **The hole:** oracle 96.2 ms net; constructor cap 85.7 ms (`synth-operation-holes/README.md:96,136`).
- **Cost (*derived*):** n log r is about 5.0e9 operations and r log² n about 1.24e10. The cap allows about 4e8
  simple operations at 5 a ns.
- **Wrong output:** they produce text positions, not the tour's ranks at phrase ends (`README.md:97-98`).
- **Record:** never priced as a hole constructor; Policriti–Prezza appears only as an analogy for first-occurrence
  copying (`routing-and-spelling/README.md:2556`).
- **Verdict:** STOP at the cost bound, by at least 10x.

**D5. LZ-End (Kreft & Navarro, DCC 2010 and TCS 2013; Kempa & Kosolobov, DCC and ESA 2017).** New: named only
in `synth/workflow/pic-synth-v{1,2}.js`.
- **Mechanism (*external*):** every copy source ends at an earlier phrase end, so a phrase is extracted without
  recursion.
- **Exactness obstruction (*derived*):** after copying T[t−ℓ..t), the chase must resume at
  rank(t−ℓ) = LF^ℓ(rank(t)). The rows of T[t−k..] and T[s−k..] share k characters, but their order is decided
  by T[t..] against T[s..]. The number of rows between them changes with k, so the offset is not constant.
  LZ-End fixes the source's end, not the target's rank. Building it also needs SA and LCP.
- **Ceiling:** 0. STOP.

**D6. Grammars.**
- **Papers (*external*):** Re-Pair on Ψ differences (González & Navarro), grammar precompression (KMK 2012),
  recompression (Jeż), prefix-free parsing and Big-BWT (Boucher et al., 2019), recursive PFP (Oliva et al.,
  2023).
- **Record (*measured*):**
  - Open's words are already an SLP (`endpoint.rs:388-401`);
  - a recompression round is 41.3x (L178);
  - second induction in band space ("Open on its own output") is a scoped obstruction, paid
    **1.0390 to 1.0480x** (`composition-probes/residual-visit-contraction/RESULTS.md:21`);
  - residual elimination at LIMIT 1 to 0 costs C+E +59% (L147);
  - nested interval cuts: L126, L157, L162; the half cut took visits from 13,525,480 to 4,486,215 at 13,341,433
    strip visits (`synthesis/interval-cut-position-census/README.md:13`).
- **Verdict:** STOP.

### E. Parallel inversion

**E1. Multi-start chains chosen by the decoder** (KKP parts; arXiv 1109.2348, "start at a point ... continue
until we hit a character from which decoding has been started by another processor"; libsais chain marks).
- **Record:** these are Open's 96 anchors. Lane drain is 26.8% idle lane-steps, and each extra anchor costs about
  270 cycles (L271). The lever is ≤ 1.3% (`live.md:33`).
- **Ceiling:** at most 4.6 ms (*derived*).

**E2. Start indices stored by the encoder** (cbloom 2021; bsc/libsais `bwt_aux`/`unbwt_aux`; Jampack's 120 units
at n/120, `bwt.cpp`).
- **Why it does not apply:** .bz2 carries a single 24-bit origPtr.
- **Ceiling:** even if the format had them, the gain is bounded by E1's lever (≤ 4.6 ms).

**E3. List ranking.**
- **Papers (*external*):** Wyllie; Anderson–Miller and Helman–JáJá; Sibeyn's sparse ruling sets; Edwards–Vishkin,
  who reduce PRAM BWT decompression to list ranking. On GPUs, Patel et al. 2012 traverse the linked list for a
  reverse BWT 2.45x faster than bzip2's, and decompression overall 1.2x faster.
- **Cost (*measured*):** chase-4 5.03 ns a row, against sort 12.19, Wyllie 44.26 and ISR 75.21.
- **Ceiling (*derived*):** replacing the chase loses 41.6 to 60.7 ms (sort) or 227.7 to 332.6 ms (Wyllie).
  Open's anchors already form a sparse ruling set.
- **Verdict:** STOP.

**E4. BCR and Ferragina–Gagie–Manzini sorted-frontier, external-memory inversion.**
- **Record:** the frontier-synchronous walk's best is 0.954 of visits, STOP (L160); the sort floor is 12.19 ns a
  row.
- **Verdict:** STOP.

### F. SIMD and scheduling

**F1. Gather chases with `vpgatherdd` or AVX-512.**
- **Record (*measured*):** gather walk 1.116 / 1.150 (L187). On the i9 `chase_k8_gather` runs 0.951 against
  `chase_k4` 0.450 ns a row, because `vpgatherdd` is GDS-mitigated (`prices.md:213`).
- **Verdict:** STOP.

**F2. AMAC (Kocberber, Falsafi & Grot, PVLDB 2015), group prefetching and coroutine interleaving.**
- **Record:** applied to the walk (`docs/journal/2026-10-29-literature-study/12-amac-research.md`; lanes; L36
  wider K > 4 regresses; L275).
- **Not yet applied:** the induction. See §4.

**F3. SMT.** The direct route runs unpinned with SMT on (`prices.md:93`). Thread policy is outside this survey.

### G. Output-side practice

**G1. FSST (Boncz, Neumann & Leis, VLDB 2020) table decoding; LZ4/Snappy wildcopy.**
- **Record:** the shipped speller is this design (`out_tail_tour.rs:297-378`). `word_copy_le16` costs 0.48 to
  0.52 ns a word, 12.8 to 13.8 ms x1 for all inline words. Related variants already ran: Inline15Len (L36) and
  uniform-64 (L245, KILL).
- **Ceiling:** at most 13.8 ms if inline copies cost nothing; about 2 to 4 ms realistic (*derived*). New name, not
  a new mechanism.

**G2. Non-temporal stores, huge pages, prefault.**
- **Record:**
  - non-temporal stores: L131 STOP, no eligible site; L184 STOP, D arm;
  - huge pages: L52, L197;
  - prefault: L255, L256; CPU 1.0285 > 1.02, STOP (`prices.md:447`).
- **Verdict:** covered.

**G3. CRC combination** (zlib's `crc32_combine` over per-word CRCs).
- **Cost (*derived*, constant unmeasured):** a carry-less multiply and reduction per visit, about 3 ns x 26.57M,
  roughly 80 ms, against the 12.75 ms CRC floor. The sparse Frobenius fold is STOP (L272).
- **Verdict:** STOP.

### H. Lower bounds

- **Comparison model:** Cotumaccio 2026 (OASIcs 132, art. 17) proves Θ(n log n) with a matching lower bound.
- **Word RAM:** O(n). No sublinear or packed inversion is known; KKP and libsais are the only documented
  k-symbol instances (`packed-inversion-sweep.md:11,29,59,62`).
- **Others:** Sinha–Weinstein local decoding and Munro–Navarro–Nekrich batched rank give no inversion speedup.
- **Implication:** nothing in the theory says Open's O(m) visits can be beaten without a longer-phrase parse.

## 4. Genuinely new to this repository, priced

| idea | prior trace | optimistic x1 ceiling (arithmetic) | verdict |
|---|---|---|---|
| LZ-End phrase-end ranks | named only in `pic-synth-v1/v2.js` | 0: the resume rank LF^ℓ(rank(t)) is not a translation of the source's | STOP (exactness) |
| RLBWT-to-LZ77 constructors (Policriti–Prezza, Ohno, Kempa) for the LZ77 hole | analogy only | 96.2 − constructor (≥ 5e9 operations) < 0; also yields positions, not ranks | STOP (cost) |
| patched leaky tunnels, decoder side | `works.csv` only | ≤ 29.5 to 33.7 oracle; bookkeeping ≥ twins' 71.7 | STOP |
| reportable shortcuts; More RLBWT tricks | `works.csv` / none | 0 (needs a known reference; no inversion content) | N/A |
| FSST-style table spelling | 0 hits | ≤ 13.8 if inline copies were free; realistic 2 to 4 | below bar |
| **two-block AMAC-interleaved induction** | no record (two-block interleave exists only for Huffman, L84, L99) | 32.666 x (1 − 2.37/4) = **13.3 optimistic**; L84's 5.1% analogue gives **1.7** | marginal; falsify cheaply (below) |
| bzip3, lbzip2-rs, libbz2-rs-sys, cbloom 2021 | bzip3 0 hits; others comparators | 0 (no new mechanism) | N/A |
| GPU inverse BWT after 2012 | none found | N/A | not found |

**Two-block AMAC-interleaved induction.**

*Mechanism.* Step two independent blocks' `eliminate` loops alternately in one worker thread, as a pair of
coroutines. One block's store-forwarded list updates and L2 node loads then overlap the other's.

*Exactness.* Trivial: each elimination runs unchanged. Proof obligations are only that the arena, `top` and
`remaining` stay separate.

*Price (*derived*).*
- **Headroom:** IPC now = 136.1 Ir / (10.83 ns x 5.294 GHz) = 2.37 (L192, `prices.md:170,173`). A 4-wide core
  caps the saving at 1 − 2.37/4 = 40.7%, so 13.3 ms.
- **Spills:** two lanes of x, y, aw, bw, left, taken, top and the base pointers exceed 15 GPRs. L187 counted 24
  rsp operations at 12 chase lanes.
- **L2 contention (*derived*):** the Narrow arena is about 121 KiB a block (1,802,974 nodes x 16 B / 233), and the
  i9's L2 is 256 KiB. Two arenas plus rules would thrash L2 toward L3 (`rand_hop_l3_1m` 10.32 against
  `rand_hop_l2_128k` 2.27 ns).
- **Predictor sharing:** two interleaved streams share the branch predictor. L224 shows the step relies on
  speculation.

*Expected.* Below the bar, about 0 to 5 ms.

*Cheapest falsifier, no timing.* An llvm-mca or callgrind run of a two-lane copy of `FlatSliceElim<Narrow>`,
with an rsp spill audit, plus a capture-based count of the combined arena and rule bytes per block pair against
256 KiB.

## 5. Why no literature transplant reaches 10 GB/s on this data

1. **The literature attacks dependent steps, and Open has already removed 87% of them.**
   - KKP and libsais make 0.5 n steps with 2 bytes a step.
   - Doubling makes 0.25 n with 4.
   - Open makes m = 0.127 n visits with 7.89 bytes each, and only those visits touch links.

   Every external method that keeps one hop per byte or pair is 2 to 8x more hops than Open, at about the same
   price a hop (`chase_k4` 0.45 against the 12-lane chase's 0.98 to 1.10 ns, which includes page writes).
2. **The r-proportional theory brings no run gain here.** n/r = 12.8 to 13.9, so every r-sized structure (2r
   phrases, B = 0.54 m intervals, r polylog constructors) is as large as or larger than Open's m-sized one. Its
   asymptotic advantages appear only at n/r ≫ 100.
3. **The remaining money is per visit, and literature consumers are no cheaper.**
   - What 10 GB/s leaves: 1.1 to 1.8 ns a retained row for construction and consumption together.
   - What visits cost today: link hop 0.98 to 1.10, inline word 0.52, LONG share 0.61, wiring 0.50; 2.7 ns a row
     before construction.
   - FSST- and LZ4-class decoders are no cheaper per code.
   - The only lever left is a parse with far fewer, longer phrases. That needs ranks at phrase ends without the
     chase. The literature has no such constructor, and LZ-End's structure does not provide one (§3 D4, D5).
4. **What is left is invention, not import.** The cheapest unexplored direction this survey can point to is still
   inside the repository's own vocabulary: an exact constructor for longer return words whose cost is sublinear
   in m (L26's reopening condition), or a consumer near 0.6 ns a visit all-in. Neither exists in the literature.

## 6. Open questions

- Does the induction's IPC of 2.37 leave real slack for a two-block interleave once two arenas of about 121 KiB
  share 256 KiB of L2? Settle it with llvm-mca or callgrind and a byte count, not timing.
- Is there a lower bound, in the cell-probe or LF-oracle model, for "the rank at the end of a known copy of
  length ℓ" below ℓ LF steps without precomputation? A proof would close the LZ77 hole formally. The literature
  gives only Cotumaccio's comparison bound and the r-polylog constructors.
- Is Patel et al.'s 2012 GPU reverse BWT plain list ranking? Its thesis PDF was unavailable, empty or protected.
- The 29.2 ms x1 of unexplained spelling CPU (`prices.md:104-106`) is not priceable from the literature; it needs
  PMU attribution.

## 7. Not covered

- **Unread primary sources:**
  - Patel et al. 2012, thesis and paper (the eScholarship PDFs downloaded empty or protected; only the abstract and
    contents were seen);
  - full texts of Nishimoto & Tabei 2021, Movi and Movi 2, Kempa 2019, "More RLBWT tricks", "Patching leaky
    tunnels", Policriti & Prezza and Ohno et al. (abstracts and the repository's probes were used; Ohno's
    practical constants are unverified);
  - lbzip2 C `decode.c`, 7-Zip's `BZip2Decoder.cpp`, pbzip2, and lbzip2-rs's `design.md` (behaviour taken from
    READMEs and docs only).
- **Not found:** GPU inverse-BWT papers after 2012, and AVX-512 figures for this VM.
- **Out of scope:** thread-count and SMT policy (`coop-workers-knee` and others); front-end (Huffman, MTF)
  literature; encoder or format changes (they help only a new format, not .bz2).
- **Excluded:** x4's four identical concatenated copies (47,419,732 = 4 x 11,854,933 bytes); block deduplication
  would be a benchmark artefact.
- **Not done:** no census tool built, no build and no timing, as the task required. All ceilings in §3 and §4 are
  screening prices.

## 8. External sources

- Kärkkäinen & Puglisi, CCP 2011: https://www.cs.helsinki.fi/u/tpkarkka/publications/ccp2011.pdf
- Kärkkäinen, Kempa & Puglisi, DCC 2012: https://www.cs.helsinki.fi/u/tpkarkka/publications/dcc2012.pdf
- libsais (v2.12.3, `libsais.c`, CHANGES): https://github.com/IlyaGrebnov/libsais
- Brown & Langmead, arXiv 2602.11029: https://arxiv.org/abs/2602.11029
- Gagie, Reportable shortcuts, arXiv 2609.06596: https://arxiv.org/abs/2609.06596
- Gagie, More RLBWT tricks, arXiv 2609.40299: https://arxiv.org/abs/2609.40299
- Bonizzoni, Cozzi, Gagie, Gao & Groot Koerkamp, Patching leaky tunnels, arXiv 2608.01387: https://arxiv.org/abs/2608.01387
- Kempa, arXiv 1712.04886: https://arxiv.org/abs/1712.04886
- Lossless data compression on GPGPU architectures, arXiv 1109.2348: https://arxiv.org/abs/1109.2348
- Patel et al., Parallel lossless data compression on the GPU: https://escholarship.org/uc/item/77c4w5rz (thesis https://escholarship.org/uc/item/7bs1x3qn)
- Edwards & Vishkin, parallel BW compression and decompression (UMD DRUM): https://drum.lib.umd.edu/
- Jampack (`bwt.cpp`, 120 decode units): https://github.com/loxxous/Jampack
- cbloom, Faster inverse BWT (2021): https://cbloomrants.blogspot.com/2021/03/faster-inverse-bwt.html
- lbzip2-rs 0.5.3: https://docs.rs/crate/lbzip2/0.5.3
- libbz2-rs-sys and the bzip2 crate: https://trifectatech.org/blog/bzip2-crate-switches-from-c-to-rust/
- bzip3: https://github.com/kspalaiologos/bzip3
