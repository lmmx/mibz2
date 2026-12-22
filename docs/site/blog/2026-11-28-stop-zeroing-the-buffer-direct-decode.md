---
title: "Stop zeroing the buffer: direct decoding across Rust and Python"
image: assets/social/blog-2026-11-28-stop-zeroing-the-buffer-direct-decode.png
description: "Removing hidden zero-fills and wrapper copies lets mibz2 decode straight into Rust buffers and Python text without unsafe code."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Stop zeroing the buffer: direct decoding across Rust and Python

Removing hidden zero-fills and wrapper copies lets mibz2 decode straight into Rust buffers and Python text without unsafe code.
{: .post-dek }

28 November 2026 · 7 min read · [Research result](#5-respecting-the-block-boundary-across-languages)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

A fast decompression core can still lose half its speed at the outer API boundary. Standard library wrappers often spend more time preparing memory than the decoder spends decompressing bytes. That hidden tax shows up when callers ask for a whole buffer, a UTF-8 text stream, or incremental push chunks.

Two new safe-Rust changes now ship on the main branch of mibz2. They remove the same wasted memory passes on both sides of the language boundary. In Rust, overriding whole-stream byte and string reads eliminates hidden buffer zeroing and intermediate block copies. In Python, a direct UTF-8 text reader and a reusable incremental decompressor replace CPython's triple-copy text wrapper. Both Python features stay strictly inside the Python 3.10 Stable ABI.

Neither change adds a single line of unsafe code. Every benchmark below was verified byte for byte in alternating fresh subprocesses on a Linux virtual machine.

**Takeaways**

- **Rust whole-stream reads cut up to 61% off CPU time and 60% off peak memory.** Decoding directly into the caller's vector removes spare-capacity zero-fills and staging copies. Wikidata and ordinary text run 4% to 6.6% faster with zero regressions across 58 cells.
- **Overriding byte reads alone missed Rust string reads.** In Rust 1.99.1, the default string reader calls an internal helper instead of delegating to a custom byte override. Overriding both methods brought the same direct path to UTF-8 strings with exact error rollback.
- **Direct Python UTF-8 text mode saves 186 MiB of peak memory on Wikidata.** Decoding straight from lent Rust block slices drops whole-file peak memory by 30%. That brings text reads within 0.8 MiB and 1.5% CPU of raw binary reads.
- **Text line lists run up to 17% faster in Python.** Reading all lines from a 28.7 MB text file drops 17.1% in CPU time on one thread. Four-thread runs drop 15.1%, while keeping one universal Stable ABI wheel.
- **Incremental push decompression runs up to 13.1 times faster than Python's standard library.** Reusing block scratch and decoding complete blocks off the Global Interpreter Lock speeds up text by 6.6 to 7.0 times. Twelve-stream Wikidata runs 13.1 times faster.

## 1. Why Rust's default whole-stream read touches memory three times

Most Rust libraries implement only the core byte-slice read method on a streaming reader. They inherit the trait's default whole-stream helpers. That convenience works well for small reads, yet it imposes three silent costs on a block decoder.

First, Rust's safe default loop cannot hand uninitialized memory to a reader. Each time the caller's output vector grows, the standard library zero-fills the new spare capacity before asking the reader to overwrite it. On a 40 MB run-heavy stream, the processor faults and writes 40 MB of zeros before decoding a single byte.

Second, our sequential reader already decoded each bzip2 block into an internal staging vector before copying slices out. With the zero-fill pass included, every decoded byte crossed memory three times. It was written once as zeros, once into the staging block, and once into the caller's vector.

Third, a subtle standard-library detail caught us during testing. In Rust 1.99.1, the default string-reading method does not call a custom byte-read override. Instead, it calls the standard library's internal default byte loop directly. Overriding byte reads alone left string callers paying the full zero-fill and copy penalty.

We also found an eager page-fault tax on the input side. Our sequential reader grew its initial 4 MiB input buffer by resizing an empty vector with zeros. That loop touched all 1,024 memory pages up front, even for a 51-byte file. Switching to allocator-zeroed allocation leaves untouched pages unmapped until input actually fills them.

## 2. Direct safe decoding into caller buffers in Rust

Fixing all four paths took zero unsafe code and kept every error-handling contract intact.

On the sequential path, the reader first drains any unread bytes left from earlier partial reads. It then decodes each remaining bzip2 block straight into the caller's vector. If a corrupt block fails halfway through, the reader truncates the vector back to that block's start. All earlier valid bytes stay intact, and the error latches cleanly.

On the parallel path, workers already produce whole decoded block vectors up to 900 KiB. When the caller passes an empty vector with zero capacity, the reader moves the first decoded block straight into it. That transfer uses zero copying and zero second allocation. Every later block appends directly and returns its empty buffer to the worker pool for reuse.

String reads reuse the same direct byte path without touching unsafe code. The reader moves the string's backing bytes into direct byte decoding, then validates UTF-8 in one pass. On any I/O failure, bad checksum, or invalid UTF-8 byte, it truncates back to the original length. The caller's string is restored completely intact.

<figure class="bf-fig" id="rust-direct-decode">
<p class="bf-title">Direct safe decoding in Rust: dataflow change and paired CPU and peak-memory cuts</p>
<!-- fig:rust-direct-decode -->
<svg viewBox="0 0 720 344" role="img" aria-label="Two-panel figure showing Rust direct whole-stream decoding. Left panel compares the previous default path, which zero-filled spare vector capacity, copied through an intermediate block buffer, and eagerly faulted 1,024 input pages, against the new safe direct path, which decodes straight into the caller vector, moves the first parallel block without copying, validates UTF-8 in one pass, and allocates input pages lazily. Right panel shows paired CPU and peak memory reductions across five corpora: onebyte sequential minus 61.0 percent CPU and minus 60.0 percent peak memory, runs sequential minus 59.9 percent CPU and minus 59.2 percent peak memory, Wikidata sequential minus 6.6 percent CPU and minus 0.4 percent peak memory, text four-thread minus 5.1 percent CPU and minus 5.7 percent peak memory, and random four-thread minus 2.2 percent CPU and minus 11.6 percent peak memory.">
<rect x="14" y="14" width="328" height="292" rx="6" style="fill:var(--bf-track);stroke:var(--bf-vz-grid);stroke-width:1"/>
<text class="bf-t-strong" x="28" y="38" style="font-size:11.5px">Rust whole-stream read path (0 unsafe)</text>

<text class="bf-tm" x="28" y="60" style="font-size:10px">Before: stdlib default loop (3 writes per byte)</text>
<rect x="28" y="68" width="300" height="30" rx="5" style="fill:var(--bf-amber-tint);stroke:var(--bf-vz-2);stroke-width:1.4"/>
<text class="bf-t-strong" x="178" y="87" text-anchor="middle" style="font-size:10px">Zero-fill spare Vec capacity (memset 0)</text>
<line x1="178" y1="98" x2="178" y2="108" style="stroke:var(--bf-vz-2);stroke-width:1.5"/>
<polygon points="174,106 182,106 178,112" style="fill:var(--bf-vz-2)"/>
<rect x="28" y="112" width="300" height="30" rx="5" style="fill:var(--bf-blue-tint);stroke:var(--bf-vz-1);stroke-width:1.4"/>
<text class="bf-t-strong" x="178" y="131" text-anchor="middle" style="font-size:10px">Decode into staging block, then copy to caller</text>
<text class="bf-tm" x="178" y="156" text-anchor="middle" style="font-size:9.5px">Plus: eager 4 MiB input resize faulted 1,024 pages</text>

<line x1="28" y1="169" x2="328" y2="169" style="stroke:var(--bf-vz-grid);stroke-width:1;stroke-dasharray:4,3"/>

<text class="bf-tm" x="28" y="187" style="font-size:10px">After: direct decode + first-block ownership move</text>
<rect x="28" y="195" width="300" height="32" rx="5" style="fill:var(--bf-green-tint);stroke:var(--bf-vz-3);stroke-width:1.6"/>
<text class="bf-t-strong" x="178" y="215" text-anchor="middle" style="font-size:10px">Seq: decode straight into caller Vec (no zero-fill)</text>
<rect x="28" y="233" width="300" height="32" rx="5" style="fill:var(--bf-green-tint);stroke:var(--bf-vz-3);stroke-width:1.6"/>
<text class="bf-t-strong" x="178" y="253" text-anchor="middle" style="font-size:10px">Par: move block 0 directly; recycle later blocks</text>
<text class="bf-tm" x="178" y="282" text-anchor="middle" style="font-size:9.5px">Single-pass UTF-8 check with rollback · lazy calloc pages</text>

<rect x="356" y="14" width="350" height="292" rx="6" style="fill:var(--bf-track);stroke:var(--bf-vz-grid);stroke-width:1"/>
<text class="bf-t-strong" x="370" y="38" style="font-size:11.5px">Paired CPU and peak-memory cuts (n = 9)</text>
<rect x="370" y="48" width="10" height="10" rx="2" style="fill:var(--bf-vz-1)"/>
<text class="bf-tm" x="385" y="57" style="font-size:9.5px">CPU reduction</text>
<rect x="470" y="48" width="10" height="10" rx="2" style="fill:var(--bf-vz-3)"/>
<text class="bf-tm" x="485" y="57" style="font-size:9.5px">Peak memory (VmHWM) cut</text>

<line x1="472" y1="70" x2="472" y2="274" style="stroke:var(--bf-vz-axis);stroke-width:1.4"/>
<line x1="524" y1="70" x2="524" y2="274" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<line x1="576" y1="70" x2="576" y2="274" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<line x1="628" y1="70" x2="628" y2="274" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<text class="bf-tm" x="472" y="290" text-anchor="middle" style="font-size:9.5px">0%</text>
<text class="bf-tm" x="524" y="290" text-anchor="middle" style="font-size:9.5px">−20%</text>
<text class="bf-tm" x="576" y="290" text-anchor="middle" style="font-size:9.5px">−40%</text>
<text class="bf-tm" x="628" y="290" text-anchor="middle" style="font-size:9.5px">−60%</text>

<text class="bf-t-strong" x="464" y="88" text-anchor="end" style="font-size:10px">onebyte (seq)</text>
<text class="bf-tm" x="464" y="101" text-anchor="end" style="font-size:9px">40 MB runs</text>
<rect x="472" y="76" width="158.6" height="12" rx="2.5" style="fill:var(--bf-vz-1)"><title>onebyte sequential read_to_end: -61.0% CPU (133.0 to 51.3 ms)</title></rect>
<text class="bf-t-strong" x="636" y="86" style="font-size:9.5px">−61.0%</text>
<rect x="472" y="90" width="156.0" height="12" rx="2.5" style="fill:var(--bf-vz-3)"><title>onebyte sequential peak memory: -60.0% (113.5 to 45.4 MiB)</title></rect>
<text class="bf-tm" x="633" y="100" style="font-size:9.5px">−60.0%</text>

<text class="bf-t-strong" x="464" y="128" text-anchor="end" style="font-size:10px">runs (seq)</text>
<text class="bf-tm" x="464" y="141" text-anchor="end" style="font-size:9px">20 MB runs</text>
<rect x="472" y="116" width="155.7" height="12" rx="2.5" style="fill:var(--bf-vz-1)"><title>runs sequential read_to_end: -59.9% CPU (71.7 to 29.3 ms)</title></rect>
<text class="bf-t-strong" x="633" y="126" style="font-size:9.5px">−59.9%</text>
<rect x="472" y="130" width="153.9" height="12" rx="2.5" style="fill:var(--bf-vz-3)"><title>runs sequential peak memory: -59.2% (61.1 to 24.9 MiB)</title></rect>
<text class="bf-tm" x="631" y="140" style="font-size:9.5px">−59.2%</text>

<text class="bf-t-strong" x="464" y="168" text-anchor="end" style="font-size:10px">Wikidata (seq)</text>
<text class="bf-tm" x="464" y="181" text-anchor="end" style="font-size:9px">210 MB JSON</text>
<rect x="472" y="156" width="17.2" height="12" rx="2.5" style="fill:var(--bf-vz-1)"><title>Wikidata sequential read_to_end: -6.6% CPU (1334.0 to 1265.4 ms)</title></rect>
<text class="bf-t-strong" x="495" y="166" style="font-size:9.5px">−6.6%</text>
<rect x="472" y="170" width="2.0" height="12" rx="1" style="fill:var(--bf-vz-3)"><title>Wikidata sequential peak memory: -0.4% (236.5 to 235.7 MiB)</title></rect>
<text class="bf-tm" x="480" y="180" style="font-size:9.5px">−0.4%</text>

<text class="bf-t-strong" x="464" y="208" text-anchor="end" style="font-size:10px">text (4 threads)</text>
<text class="bf-tm" x="464" y="221" text-anchor="end" style="font-size:9px">28.7 MB text</text>
<rect x="472" y="196" width="13.3" height="12" rx="2.5" style="fill:var(--bf-vz-1)"><title>text 4-thread read_to_end: -5.1% CPU (387.5 to 366.9 ms)</title></rect>
<text class="bf-t-strong" x="491" y="206" style="font-size:9.5px">−5.1%</text>
<rect x="472" y="210" width="14.8" height="12" rx="2.5" style="fill:var(--bf-vz-3)"><title>text 4-thread peak memory: -5.7% (92.8 to 87.4 MiB)</title></rect>
<text class="bf-tm" x="492" y="220" style="font-size:9.5px">−5.7%</text>

<text class="bf-t-strong" x="464" y="248" text-anchor="end" style="font-size:10px">random (4 threads)</text>
<text class="bf-tm" x="464" y="261" text-anchor="end" style="font-size:9px">16 MB random</text>
<rect x="472" y="236" width="5.7" height="12" rx="2" style="fill:var(--bf-vz-1)"><title>random 4-thread read_to_end: -2.2% CPU (507.1 to 488.7 ms)</title></rect>
<text class="bf-t-strong" x="484" y="246" style="font-size:9.5px">−2.2%</text>
<rect x="472" y="250" width="30.2" height="12" rx="2.5" style="fill:var(--bf-vz-3)"><title>random 4-thread peak memory: -11.6% (74.4 to 65.8 MiB)</title></rect>
<text class="bf-tm" x="508" y="260" style="font-size:9.5px">−11.6%</text>

<text class="bf-tm" x="706" y="330" text-anchor="end" style="font-size:10px">Paired fresh-subprocess Linux VM trials (9 rounds; 0 regressions across all 58 corpus, thread, and API cells).</text>
</svg>
<figcaption>Left: removing spare-capacity zero-fills and intermediate block copies drops Rust
whole-stream reads from three memory passes to one. Right: expansive run-heavy streams drop 60% in
both CPU time and peak memory, while Wikidata, text, and random all improve with zero
regressions.</figcaption>
</figure>

We tested these changes over nine alternating fresh-subprocess rounds on a four-vCPU Linux virtual machine. All 58 cells improved or stayed flat with zero regressions:

- **Expansive run-heavy streams:** single-byte runs dropped **61.0% in CPU** and **60.0% in peak memory**. Peak resident memory fell from 113.5 MiB down to 45.4 MiB. Mixed runs dropped **59.9% in CPU** and **59.2% in peak memory**, falling from 61.1 MiB to 24.9 MiB. Parallel runs across one to eight threads saw matching 50% to 59% cuts.
- **Wikidata JSON:** sequential byte reads dropped **6.3% to 6.6% in CPU time** on 209.7 MB. Four-thread string reads cut **4.0% CPU** and **4.1% peak memory**, dropping from 298.1 MiB to 285.8 MiB.
- **Ordinary text and random data:** four-thread text byte reads dropped **5.1% in CPU** and **5.7% in peak memory**. Four-thread random reads cut **11.6% off peak memory** by avoiding duplicated growth buffers, falling from 74.4 MiB to 65.8 MiB.

## 3. Cutting 186 MiB off Python UTF-8 text mode

Our [earlier Python line-delivery post](2026-11-28-python-line-delivery-stable-abi.md) removed CPython's redundant binary buffer. That work accelerated raw binary line iteration up to 26 times inside one universal Stable ABI wheel. Two major Python surfaces still remained: UTF-8 text mode and incremental push decompression.

Until now, mibz2's file opener supported binary mode only. Anyone reading compressed logs or JSON dumps as strings had to wrap mibz2 in CPython's standard text wrapper.

That wrapper repeats the exact staging mistake we just fixed in Rust. It pulls 8 KiB chunks into temporary bytes objects, then decodes them into an internal character buffer. Finally, it slices or joins lines to hand back to the caller. That pipeline adds three copies per byte on top of parallel decoding.

Raising CPython's internal text chunk size from 8 KiB to 256 KiB actually hurt. On 28.7 MB of text, CPU time regressed from 754.8 ms to 793.1 ms. Peak memory also rose by 7.4 MiB because the oversized character buffer evicted L1 and L2 caches. On 210 MB of Wikidata JSON, reading the whole file through the standard wrapper spiked peak memory to **621.4 MiB**. That is nearly three times the decoded output and 187 MiB above binary reads.

mibz2 now supports native text mode directly in its opener while keeping full standard-library compatibility:

- **Direct UTF-8 decoding from lent block slices.** For strict UTF-8 streams with standard newlines, Rust decodes straight from the lent block slice into Python strings via the Stable ABI. Temporary bytes chunks and the extra character buffer vanish completely.
- **Safe eight-byte newline scanning across block boundaries.** Pure integer operations scan eight bytes at a time for line feeds and carriage returns. Multi-byte UTF-8 characters and carriage-return pairs stay intact whenever they cross a bzip2 block boundary.
- **Shared lock handle with zero per-line borrow churn.** Extracting a shared reader handle removed PyO3's per-line borrow overhead during iteration. Single-thread text iteration speedup more than doubled, jumping from 3.7% to 8.7%.
- **Exact error parity and clean fallback.** When invalid UTF-8 bytes appear, Rust delegates that slice to CPython's own strict decoder. Exception offsets and messages therefore match character for character. Non-UTF-8 encodings and custom error handlers fall back cleanly to the standard wrapper.

On 210 MB of Wikidata JSON, single-thread whole-file text reads dropped **11.9% in CPU time**, falling from 1,870.6 ms to 1,647.4 ms. Peak memory fell **186.4 MiB**, dropping **30.0%** from 621.4 MiB down to 435.0 MiB. Native UTF-8 text reads now sit within 1.5% CPU and 0.8 MiB memory of raw binary reads. On 28.7 MB of text with 793,778 lines, reading all lines dropped **17.1% in CPU** on one thread and **15.1%** on four threads.

## 4. Incremental push decompression in Python

Not every Python pipeline pulls bytes from a seekable file. HTTP clients, asynchronous downloaders, cloud object streams, and archive extractors push arbitrary compressed chunks into a stateful decompressor.

Python's standard library provides an incremental bzip2 decompressor for those callers. It runs single-threaded C libbzip2 at roughly 13 MB/s on Wikidata.

mibz2 now ships a drop-in incremental decompressor matching the full standard interface. It supports bounded output limits, end-of-stream flags, unused trailing bytes for multi-stream handoff, and standard end-of-file errors. Internally, it reuses its BWT scratch, symbol scratch, and output buffers across incoming chunks. It compacts its input buffer in amortized constant time and decodes complete blocks off the Global Interpreter Lock.

<figure class="bf-fig" id="python-text-and-push">
<p class="bf-title">Direct Python UTF-8 text mode savings (left) and incremental decompressor speedup vs standard library (right)</p>
<!-- fig:python-text-and-push -->
<svg viewBox="0 0 720 338" role="img" aria-label="Two-panel chart of Python text mode and incremental push decompressor gains under the Python 3.10 Stable ABI with zero unsafe code. Left panel shows paired reductions versus Python's TextIOWrapper: Wikidata 1-thread whole-file text read minus 11.9 percent CPU and minus 30.0 percent peak memory (186.4 MiB saved), Wikidata 4-thread text read minus 7.1 percent CPU and minus 8.3 percent peak memory (42.3 MiB saved), text 1-thread readlines minus 17.1 percent CPU, text 4-thread readlines minus 15.1 percent CPU, and text 1-thread line iteration minus 8.7 percent CPU. Right panel shows incremental BZ2Decompressor CPU speedup versus Python standard library bz2.BZ2Decompressor: Wikidata 12-stream 64 KiB feed 13.1 times faster (16.5 seconds down to 1.26 seconds), text 256 KiB feed 7.0 times faster, text 64 KiB bounded output 6.8 times faster, text 1 MiB feed 6.7 times faster, and text 64 KiB feed 6.6 times faster.">
<rect x="14" y="14" width="338" height="286" rx="6" style="fill:var(--bf-track);stroke:var(--bf-vz-grid);stroke-width:1"/>
<text class="bf-t-strong" x="28" y="38" style="font-size:11.5px">UTF-8 text mode vs TextIOWrapper</text>
<rect x="28" y="48" width="10" height="10" rx="2" style="fill:var(--bf-vz-1)"/>
<text class="bf-tm" x="43" y="57" style="font-size:9.5px">CPU reduction</text>
<rect x="130" y="48" width="10" height="10" rx="2" style="fill:var(--bf-vz-3)"/>
<text class="bf-tm" x="145" y="57" style="font-size:9.5px">Peak memory cut</text>

<line x1="144" y1="70" x2="144" y2="268" style="stroke:var(--bf-vz-axis);stroke-width:1.4"/>
<line x1="180" y1="70" x2="180" y2="268" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<line x1="216" y1="70" x2="216" y2="268" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<line x1="252" y1="70" x2="252" y2="268" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<text class="bf-tm" x="144" y="284" text-anchor="middle" style="font-size:9.5px">0%</text>
<text class="bf-tm" x="180" y="284" text-anchor="middle" style="font-size:9.5px">−10%</text>
<text class="bf-tm" x="216" y="284" text-anchor="middle" style="font-size:9.5px">−20%</text>
<text class="bf-tm" x="252" y="284" text-anchor="middle" style="font-size:9.5px">−30%</text>

<text class="bf-t-strong" x="136" y="88" text-anchor="end" style="font-size:10px">Wikidata read (1T)</text>
<text class="bf-tm" x="136" y="101" text-anchor="end" style="font-size:9px">210 MB JSON</text>
<rect x="144" y="76" width="42.9" height="12" rx="2.5" style="fill:var(--bf-vz-1)"><title>Wikidata 1T text read(): -11.93% CPU (1870.6 to 1647.4 ms)</title></rect>
<text class="bf-t-strong" x="192" y="86" style="font-size:9.5px">−11.9%</text>
<rect x="144" y="90" width="108.0" height="12" rx="2.5" style="fill:var(--bf-vz-3)"><title>Wikidata 1T text read() HWM: -30.0% (621.4 to 435.0 MiB, -186.4 MiB)</title></rect>
<text class="bf-t-strong" x="257" y="100" style="font-size:9.5px">−30% (−186M)</text>

<text class="bf-t-strong" x="136" y="128" text-anchor="end" style="font-size:10px">Wikidata read (4T)</text>
<text class="bf-tm" x="136" y="141" text-anchor="end" style="font-size:9px">210 MB JSON</text>
<rect x="144" y="116" width="25.7" height="12" rx="2.5" style="fill:var(--bf-vz-1)"><title>Wikidata 4T text read(): -7.14% CPU (1828.1 to 1697.6 ms)</title></rect>
<text class="bf-t-strong" x="175" y="126" style="font-size:9.5px">−7.1%</text>
<rect x="144" y="130" width="29.9" height="12" rx="2.5" style="fill:var(--bf-vz-3)"><title>Wikidata 4T text read() HWM: -8.3% (511.4 to 469.1 MiB, -42.3 MiB)</title></rect>
<text class="bf-tm" x="179" y="140" style="font-size:9.5px">−8.3% (−42M)</text>

<text class="bf-t-strong" x="136" y="170" text-anchor="end" style="font-size:10px">text readlines (1T)</text>
<text class="bf-tm" x="136" y="183" text-anchor="end" style="font-size:9px">793,778 lines</text>
<rect x="144" y="162" width="61.6" height="16" rx="2.5" style="fill:var(--bf-vz-1)"><title>text 1T readlines(): -17.10% CPU (568.0 to 470.9 ms), HWM flat</title></rect>
<text class="bf-t-strong" x="211" y="174" style="font-size:9.5px">−17.1% CPU</text>

<text class="bf-t-strong" x="136" y="210" text-anchor="end" style="font-size:10px">text readlines (4T)</text>
<text class="bf-tm" x="136" y="223" text-anchor="end" style="font-size:9px">793,778 lines</text>
<rect x="144" y="202" width="54.3" height="16" rx="2.5" style="fill:var(--bf-vz-1)"><title>text 4T readlines(): -15.09% CPU (622.8 to 528.8 ms)</title></rect>
<text class="bf-t-strong" x="203" y="214" style="font-size:9.5px">−15.1% CPU</text>

<text class="bf-t-strong" x="136" y="250" text-anchor="end" style="font-size:10px">text line iter (1T)</text>
<text class="bf-tm" x="136" y="263" text-anchor="end" style="font-size:9px">793,778 lines</text>
<rect x="144" y="242" width="31.5" height="16" rx="2.5" style="fill:var(--bf-vz-1)"><title>text 1T line iteration: -8.74% CPU (741.6 to 676.7 ms)</title></rect>
<text class="bf-t-strong" x="181" y="254" style="font-size:9.5px">−8.7% CPU</text>

<rect x="368" y="14" width="338" height="286" rx="6" style="fill:var(--bf-track);stroke:var(--bf-vz-grid);stroke-width:1"/>
<text class="bf-t-strong" x="382" y="38" style="font-size:11.5px">Incremental decompressor vs stdlib bz2</text>
<text class="bf-tm" x="382" y="55" style="font-size:9.5px">Single-thread CPU speedup (higher is faster)</text>

<line x1="484" y1="70" x2="484" y2="268" style="stroke:var(--bf-vz-axis);stroke-width:1.4"/>
<line x1="540" y1="70" x2="540" y2="268" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<line x1="596" y1="70" x2="596" y2="268" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<line x1="652" y1="70" x2="652" y2="268" style="stroke:var(--bf-vz-grid);stroke-width:1"/>
<text class="bf-tm" x="484" y="284" text-anchor="middle" style="font-size:9.5px">0×</text>
<text class="bf-tm" x="540" y="284" text-anchor="middle" style="font-size:9.5px">5×</text>
<text class="bf-tm" x="596" y="284" text-anchor="middle" style="font-size:9.5px">10×</text>
<text class="bf-tm" x="652" y="284" text-anchor="middle" style="font-size:9.5px">15×</text>

<text class="bf-t-strong" x="476" y="92" text-anchor="end" style="font-size:10px">Wikidata 64 KiB</text>
<text class="bf-tm" x="476" y="105" text-anchor="end" style="font-size:9px">12 streams</text>
<rect x="484" y="83" width="146.6" height="18" rx="3" style="fill:var(--bf-vz-3)"><title>Wikidata 12-stream 64 KiB feed: 16,498 to 1,260 ms CPU (13.09x faster, 48.4 MiB HWM)</title></rect>
<text class="bf-t-strong" x="636" y="96" style="font-size:10px">13.1×</text>

<text class="bf-t-strong" x="476" y="132" text-anchor="end" style="font-size:10px">text 256 KiB</text>
<text class="bf-tm" x="476" y="145" text-anchor="end" style="font-size:9px">unlimited out</text>
<rect x="484" y="123" width="77.8" height="18" rx="3" style="fill:var(--bf-vz-1)"><title>text 256 KiB feed: 2,198 to 316.5 ms CPU (6.95x faster, 36.1 MiB HWM)</title></rect>
<text class="bf-t-strong" x="567" y="136" style="font-size:10px">7.0×</text>

<text class="bf-t-strong" x="476" y="172" text-anchor="end" style="font-size:10px">text bounded</text>
<text class="bf-tm" x="476" y="185" text-anchor="end" style="font-size:9px">64 KiB cap</text>
<rect x="484" y="163" width="75.7" height="18" rx="3" style="fill:var(--bf-vz-1)"><title>text 64 KiB feed with 64 KiB max_length: 2,192 to 324.4 ms CPU (6.76x faster, 27.8 MiB HWM)</title></rect>
<text class="bf-t-strong" x="565" y="176" style="font-size:10px">6.8×</text>

<text class="bf-t-strong" x="476" y="212" text-anchor="end" style="font-size:10px">text 1 MiB</text>
<text class="bf-tm" x="476" y="225" text-anchor="end" style="font-size:9px">unlimited out</text>
<rect x="484" y="203" width="75.4" height="18" rx="3" style="fill:var(--bf-vz-1)"><title>text 1 MiB feed: 2,227 to 330.9 ms CPU (6.73x faster, 49.5 MiB HWM)</title></rect>
<text class="bf-t-strong" x="565" y="216" style="font-size:10px">6.7×</text>

<text class="bf-t-strong" x="476" y="252" text-anchor="end" style="font-size:10px">text 64 KiB</text>
<text class="bf-tm" x="476" y="265" text-anchor="end" style="font-size:9px">unlimited out</text>
<rect x="484" y="243" width="74.4" height="18" rx="3" style="fill:var(--bf-vz-1)"><title>text 64 KiB feed: 2,110 to 318.0 ms CPU (6.64x faster, 29.9 MiB HWM)</title></rect>
<text class="bf-t-strong" x="564" y="256" style="font-size:10px">6.6×</text>

<text class="bf-tm" x="706" y="324" text-anchor="end" style="font-size:10px">Alternating fresh-subprocess Linux container trials (Python 3.12, abi3-py310, 100% SHA-256 parity).</text>
</svg>
<figcaption>Left: direct Rust UTF-8 text mode removes CPython's triple-copy TextIOWrapper, saving
186 MiB of peak memory on Wikidata and up to 17.1% CPU on text line lists. Right: mibz2's reusable
incremental decompressor runs 6.6× to 13.1× faster than Python's standard library while holding
peak memory between 28 and 50 MiB.</figcaption>
</figure>

Across all five push-decompression workloads, mibz2 beat Python's standard library by a wide margin. On text, CPU time fell from roughly 2.1 seconds down to 0.32 seconds, a **6.6× to 7.0× speedup**. On twelve-stream Wikidata, CPU time dropped from 16.5 seconds to 1.26 seconds, a **13.1× speedup**. Peak resident memory stayed modest throughout, sitting between 27.8 and 49.5 MiB.

## 5. Respecting the block boundary across languages

Looking at both changes side by side reveals one clear design rule. Both Rust's generic byte-reading trait and Python's layered I/O stack were designed around small, unbuffered kernel reads. When a block-parallel bzip2 decoder sits underneath them, generic defaults force extra memory passes. Rust zero-fills spare vector capacity before overwriting it, while Python bounces 8 KiB chunks into an oversized character buffer.

Respecting the natural 900 KiB bzip2 block boundary removes that waste in both languages without trading away safety. Rust moves whole decoded blocks straight into the caller's vector or string. Python lends the same block slice directly into UTF-8 string creation and reuses block scratch across push chunks. All of it stays in safe Rust inside one universal Python 3.10 Stable ABI wheel.

All timings above come from paired container benchmarks confirming API-layer CPU and memory savings. Physical workstation release verification stays separate through our automated hardware preflight gate. Both advances are merged on the main branch today and queued for the next mibz2 release.

*Update (22 December 2026).* The kernel also zeroes new memory before a program can write to it. [When returning the output becomes the bottleneck](2026-12-22-when-returning-the-output-becomes-the-bottleneck.md) follows that cost through the parallel whole-output call.

---

**Sources:**

- Rust direct whole-stream byte and string decoding: [#1398](https://github.com/lmmx/mibz2/pull/1398) (`b4135e21`), [lab notebook](https://github.com/lmmx/mibz2/blob/1c83b8aa/docs/notebook/2026-11-28-bzreader-read-to-end.md).
- Python direct UTF-8 text mode and incremental push decompressor: [#1397](https://github.com/lmmx/mibz2/pull/1397) (`318c870b`), [lab notebook](https://github.com/lmmx/mibz2/blob/1c83b8aa/docs/notebook/2026-11-28-python-rt-and-decompressor.md).
- Earlier binary Python line-delivery post: [Twenty-six times faster line iteration in Python without leaving the Stable ABI](2026-11-28-python-line-delivery-stable-abi.md).
