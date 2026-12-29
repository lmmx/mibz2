---
title: "When returning the output becomes the bottleneck"
image: assets/social/blog-2026-12-22-when-returning-the-output-becomes-the-bottleneck.png
description: "When decoding outruns the supply of fresh memory, returning the result becomes the slowest step and changing where each thread writes is the remedy."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# When returning the output becomes the bottleneck

When decoding outruns the supply of fresh memory, returning the result becomes the slowest step and changing where each thread writes is the remedy.
{: .post-dek }

22 December 2026 · 13 min read · [Research result](#7-what-to-do-with-this-and-what-is-open)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

A decompressor can work out its answer faster than it can hand that answer over. The caller asks for
the whole output in one buffer, the decoding threads finish their share, and the program still waits,
because the buffer it was promised does not yet exist in any physical sense. The operating system has
reserved a range of addresses and will supply the memory behind it only as each part is first
written. For an output of several hundred megabytes, that supply is a substantial job, and it does
not shrink when the decoder gets better.

mibz2, our parallel decoder for bzip2 files, reached this point in December. With eight threads it
took *longer* to return 210 MB than with four. Most of what we gained over the
following week came from changing which thread writes the result, and where. On a ten-core
workstation, the call that returns an 839 MB output went from 183 to 138 ms between releases 0.5.30
and 0.5.35. What remains includes a cost no arrangement of threads removes. In a
matched experiment on a virtual machine, giving the decoder a buffer whose memory was already present
saved about 70 ms a call, roughly a fifth of the time, with the decoding work unchanged.

So how can returning bytes that have already been computed be the slow part?

## 1. What does it cost to write to new memory?

When a program allocates a large buffer, the kernel records that the addresses are valid and stops
there. Memory is managed in **pages**, 4,096 bytes each on the machines here. The first write to a
page that has nothing behind it interrupts the program: the processor raises a
[page fault](https://docs.kernel.org/admin-guide/mm/concepts.html), and the kernel finds a free page,
fills it with zeros so that no other program's data can leak through, and enters it in the process's
page table. Only then does the write go ahead. When the buffer is freed, all of those entries have to
be taken down again.

An output of 838.8 MB has about 205,000 such pages, so this happens about 205,000 times. The number
depends on the size of the output and on nothing else. A block that was hard to decode and a block
that was easy cost the same to put into new memory.

A small test shows how much of a write this can be. On a virtual machine with four virtual CPUs, one
thread took 85 ms to fill 220 MB of new memory from a source already in cache. Writing a single
byte to each page of the same buffer, which forces every fault and moves almost no data, took 72 ms.
Most of the time spent "copying" was the kernel supplying pages.

The same cost is visible inside the decoder. Our usual test file is an
extract of the Wikidata database dump that decodes to 210 MB, and one thread of a similar virtual
machine took about 335 ms over it. About 27% of that, 90 ms, went on appending bytes that were
already finished to an output whose pages were not there yet. Not all of that is the kernel's, since
the bytes do have to be copied. When the memory allocator was told to keep the previous run's pages,
the whole decode took 15% less time.

Nor does a program that decodes many files pay this only once. The standard allocator on most Linux
systems, glibc's, hands a freed block this large
[straight back to the kernel](https://man7.org/linux/man-pages/man3/mallopt.3.html). The next call
then begins again with nothing. The cost is per page and per call.

One thread at 335 ms can absorb a cost like this. The difficulty comes when ten threads share the
decoding and one of them has to supply the memory.

## 2. Why did more threads make it slower?

A bzip2 file is a chain of independently compressed blocks, each up to 900 kB before compression, so
the blocks can be decoded on separate threads. In release 0.5.25 they were: each worker decoded a
block into a buffer of its own. The calling thread then copied the blocks, in order, onto the end of
the result. Every page fault, every zeroed page and every copied byte of the output belonged to that
one thread.

Our workstation is an Intel i9-10900K with ten cores. A run that returned 210 MB this way took 99 ms
with four threads and 112 ms with eight. More workers had made the decoding faster, and all that did was
deliver blocks sooner to a thread that could not keep up.

Supplying memory is work that divides well, though. In the small test above, four threads filled
the buffer in 30 ms where one took 85. Releases 0.5.26 and 0.5.27 used that in two steps.

**First, a helper took the faults.** In 0.5.26 a second thread ran a little ahead of the copying
thread and touched each page, so that the page was present when the copy arrived. The two costs now
overlapped instead of adding up. With ten threads the time fell from 113 to 87 ms. Ordinary text,
whose test output is only 7.9 MB, gained nothing from the helper and ran up to 3% slower at some
thread counts, about half a millisecond.

**That left one thread copying and one faulting.** We could tell this pair was the limit because
exchanging the decoder behind them changed nothing. A different parallel design, one that was faster
when blocks did not have to be assembled, took the same 91 ms or so to return the 210 MB. In 0.5.27
the position of each block in the result is therefore worked out as it arrives, and two to four
threads, depending on the machine, write blocks there at the same time. Each takes the faults for the pages it writes. At
twelve threads the time fell from 97 to 87 ms. At four threads, where there was no
waiting left to remove, the extra copiers cost 2%, about 1.9 ms.

These first two steps apply on any machine. They spread the cost of a second write without asking
whether that write was needed.

## 3. Why copy the blocks at all?

A worker that already has the decoded bytes could put them in the result itself. The obstacle is that
it does not know where they go. Suppose three blocks decode to 500, 620 and 480 kB. The third belongs
at offset 1,120 kB, but that number is the sum of the first two lengths, and a bzip2 file does not
record any block's decoded length. The last stage of decoding expands runs of repeated bytes, so the
length is known only once the block has been nearly decoded.

Release 0.5.31 resolves this by splitting each block's work in two. A worker first decodes the block
to the point just before that last expansion, in a private buffer, and counts how long the result
will be. Once every earlier block has been counted, the block has an exact place in the result, and
whichever worker is free expands it there. The shared copying threads are gone, along with the
finished block they used to copy. The larger test here is four copies of the
Wikidata extract end to end, 839 MB of output. The call went from 183 to 171 ms on it, and the
processor time for the whole run fell by 14%.

The private buffer was the next cost to be exposed. A block's text was written there, then read
again in full to expand its runs into the result. Release 0.5.32 expands the runs and computes
the checksum a few kilobytes at a time, while the text is still in the processor's nearest cache,
and the call fell to 161 ms. Blocks that take this path are then finished in the private buffer,
however, and still have to be copied into the result.

Release 0.5.33 removes that copy with a change we call the **deferred interval tour**. mibz2's
[main decoding method](2026-11-19-open-returns.md) does not produce text one byte at a time. It
produces a list of short words and the order in which to write them, and that ordered list is the
tour. When the block already has a buffer of its own, [the list can sit in the part of that buffer not
yet written](2026-12-22-unwritten-output-as-scratch-space.md); here there is no such buffer yet. The decoder can work out the exact length of the final text from the list, before writing any of
it. So the worker keeps only the list, waits for the block's place, and then spells the words
directly into the result, computing the checksum as it goes. The finished text is written once, where
the caller will read it. The call fell to 145 ms. On this file 932 of the 1,724 blocks take this
path, and they hold all but about 35 kB of the output. The rest are tiny and are placed as before.

<figure class="bf-fig" id="who-pays">
<p class="bf-title">Who does each part of returning a fresh buffer</p>
<!-- fig:who-pays -->
<svg viewBox="0 0 720 394" role="img" aria-label="Six rows show who does each part of returning a fresh buffer. Before 0.5.26 one thread faults, zeroes and writes every page. In 0.5.26 a second thread takes the faults. In 0.5.27 four threads fault and write. In 0.5.31 and 0.5.32 up to ten workers do. In 0.5.33 the private buffer for the text goes too. Only a kept buffer removes the fault, the zeroing and the free."><rect x="172" y="12" width="11" height="11" rx="2" style="fill:var(--bf-vz-axis)"/><text class="bf-t-strong" x="189" y="22">Private buffer</text><text class="bf-tm" x="172" y="40">holds the text first</text><rect x="312" y="12" width="11" height="11" rx="2" style="fill:var(--bf-vz-2)"/><text class="bf-t-strong" x="329" y="22">Fault and zero</text><text class="bf-tm" x="312" y="40">the kernel's part</text><rect x="452" y="12" width="11" height="11" rx="2" style="fill:var(--bf-vz-1)"/><text class="bf-t-strong" x="469" y="22">Write</text><text class="bf-tm" x="452" y="40">the result's bytes</text><rect x="612" y="12" width="11" height="11" rx="2" style="fill:var(--bf-vz-4)"/><text class="bf-t-strong" x="629" y="22">Free</text><text class="bf-tm" x="612" y="40"></text><text class="bf-tm" x="612" y="40">after the call</text><line x1="8" y1="54" x2="712" y2="54" style="stroke:var(--bf-vz-grid);stroke-width:1"/><text class="bf-t-strong" x="8" y="79">Before 0.5.26</text><text class="bf-tm" x="8" y="96">one thread assembles</text><g><title>Before 0.5.26: private buffer, 10 threads</title><rect x="172" y="64.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="68.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="71.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="75.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="78.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="82.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="85.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="89.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="92.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="96.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/></g><g><title>Before 0.5.26: fault and zero, one thread</title><rect x="312" y="77.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-2)"/></g><g><title>Before 0.5.26: write, one thread</title><rect x="452" y="77.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-1)"/></g><g><title>Before 0.5.26: free, one thread</title><rect x="612" y="77.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-4)"/></g><line x1="8" y1="110" x2="712" y2="110" style="stroke:var(--bf-vz-grid);stroke-width:1"/><text class="bf-t-strong" x="8" y="135">0.5.26</text><text class="bf-tm" x="8" y="152">a helper touches ahead</text><g><title>0.5.26: private buffer, 10 threads</title><rect x="172" y="120.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="124.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="127.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="131.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="134.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="138.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="141.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="145.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="148.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="152.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/></g><g><title>0.5.26: fault and zero, one thread</title><rect x="312" y="133.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-2)"/></g><g><title>0.5.26: write, one thread</title><rect x="452" y="133.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-1)"/></g><g><title>0.5.26: free, one thread</title><rect x="612" y="133.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-4)"/></g><line x1="8" y1="166" x2="712" y2="166" style="stroke:var(--bf-vz-grid);stroke-width:1"/><text class="bf-t-strong" x="8" y="191">0.5.27</text><text class="bf-tm" x="8" y="208">four threads copy</text><g><title>0.5.27: private buffer, 10 threads</title><rect x="172" y="176.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="180.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="183.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="187.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="190.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="194.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="197.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="201.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="204.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="208.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/></g><g><title>0.5.27: fault and zero, 4 threads</title><rect x="312" y="178.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="186.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="194.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="202.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-2)"/></g><g><title>0.5.27: write, 4 threads</title><rect x="452" y="178.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="186.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="194.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="202.0" width="25" height="6" rx="1.2" style="fill:var(--bf-vz-1)"/></g><g><title>0.5.27: free, one thread</title><rect x="612" y="189.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-4)"/></g><line x1="8" y1="222" x2="712" y2="222" style="stroke:var(--bf-vz-grid);stroke-width:1"/><text class="bf-t-strong" x="8" y="247">0.5.31 and 0.5.32</text><text class="bf-tm" x="8" y="264">workers fill final place</text><g><title>0.5.31 and 0.5.32: private buffer, 10 threads</title><rect x="172" y="232.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="236.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="239.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="243.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="246.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="250.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="253.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="257.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="260.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/><rect x="172" y="264.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-axis)"/></g><g><title>0.5.31 and 0.5.32: fault and zero, 10 threads</title><rect x="312" y="232.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="236.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="239.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="243.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="246.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="250.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="253.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="257.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="260.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="264.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/></g><g><title>0.5.31 and 0.5.32: write, 10 threads</title><rect x="452" y="232.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="236.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="239.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="243.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="246.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="250.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="253.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="257.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="260.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="264.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/></g><g><title>0.5.31 and 0.5.32: free, one thread</title><rect x="612" y="245.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-4)"/></g><line x1="8" y1="278" x2="712" y2="278" style="stroke:var(--bf-vz-grid);stroke-width:1"/><text class="bf-t-strong" x="8" y="303">0.5.33</text><text class="bf-tm" x="8" y="320">text spelled in place</text><line x1="172" y1="306" x2="188" y2="306" style="stroke:var(--bf-muted);stroke-width:1.5"/><text class="bf-tm" x="195" y="310">gone</text><g><title>0.5.33: fault and zero, 10 threads</title><rect x="312" y="288.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="292.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="295.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="299.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="302.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="306.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="309.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="313.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="316.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/><rect x="312" y="320.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-2)"/></g><g><title>0.5.33: write, 10 threads</title><rect x="452" y="288.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="292.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="295.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="299.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="302.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="306.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="309.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="313.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="316.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="320.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/></g><g><title>0.5.33: free, one thread</title><rect x="612" y="301.0" width="100" height="10" rx="1.2" style="fill:var(--bf-vz-4)"/></g><line x1="8" y1="334" x2="712" y2="334" style="stroke:var(--bf-vz-grid);stroke-width:1"/><text class="bf-t-strong" x="8" y="359">Kept buffer</text><text class="bf-tm" x="8" y="376">research, on a VM</text><line x1="172" y1="362" x2="188" y2="362" style="stroke:var(--bf-muted);stroke-width:1.5"/><text class="bf-tm" x="195" y="366">gone</text><line x1="312" y1="362" x2="328" y2="362" style="stroke:var(--bf-muted);stroke-width:1.5"/><text class="bf-tm" x="335" y="366">gone</text><g><title>Kept buffer: write, 10 threads</title><rect x="452" y="344.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="348.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="351.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="355.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="358.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="362.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="365.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="369.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="372.5" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/><rect x="452" y="376.0" width="10" height="2.4" rx="1.2" style="fill:var(--bf-vz-1)"/></g><line x1="612" y1="362" x2="628" y2="362" style="stroke:var(--bf-muted);stroke-width:1.5"/><text class="bf-tm" x="635" y="366">gone</text><line x1="594" y1="8" x2="594" y2="390" style="stroke:var(--bf-muted);stroke-width:1.2;stroke-dasharray:4,4"/></svg>
<figcaption>Conceptual, not measured: each bar is one thread and its length stands for elapsed time, so
sharing a job makes it shorter without making it less work. In 0.5.26 the fault and the write overlap;
before it, one thread did both in turn. The 0.5.33 row describes the blocks that take the deferred
route. Every release still has the kernel's part and the free, and only the last row, which is not in any
release, removes them from each call.</figcaption>
</figure>

This is what each step measured on the workstation, always on Wikidata. The first two were recorded with a clock
that also covers reading the file and checking the output. The later ones time the call alone, on the
larger file, so the two groups cannot be joined into one series.

| Release | Clock and output | Threads | Before → after (ms) | Time ratio (95% interval) |
| --- | --- | ---: | ---: | ---: |
| 0.5.26 | whole run, 210 MB | 10 | 112.7 → 87.1 | 0.785 (0.762–0.808) |
| 0.5.27 | whole run, 210 MB | 12 | 97.2 → 87.2 | 0.901 (0.881–0.922) |
| 0.5.31 | call only, 839 MB | 10 | 183.1 → 170.8 | 0.936 (0.926–0.946) |
| 0.5.32 | call only, 839 MB | 10 | 170.8 → 160.6 | 0.949 (0.935–0.962) |
| 0.5.33 | call only, 839 MB | 10 | 160.0 → 145.3 | 0.907 (0.889–0.924) |
| 0.5.34 | call only, 839 MB | 10 | 144.8 → 142.4 | 0.974 (0.960–0.989) |
| 0.5.35 | call only, 839 MB | 10 | 143.7 → 137.8 | 0.962 (0.950–0.974) |

Each row is a separate experiment comparing a release with the one before it, in 10 to 16 paired rounds
with every CPU available. Each run is a new process that makes one call and gets a fresh result, so
no row includes any reuse of memory. Every row but the first compares the
published releases; the first runs 0.5.25's way of assembling the output inside 0.5.26. The gain in
0.5.34 comes from the decoding itself, not from memory. We have not isolated the cause of the smaller time in
0.5.35. A comparison made before that release found no clear change (0.994, interval 0.975–1.014), on a
longer clock that also covers reading the file, checking the output and freeing it.

At 137.8 ms the call returns 6.09 GB of output a second, into a buffer that is new each time. The
[release notes](https://github.com/lmmx/mibz2/releases/tag/v0.5.34) give 265 ms for the same function
in 0.5.34, because the clock in that comparison also covers reading the compressed file, hashing the output on one thread, and
releasing the memory.

The steps from 0.5.31 on have conditions. Until 0.5.33 they ran only on this model of processor. Since
0.5.34 they run where a process may use at least eight cores, with both hardware threads of each and
no CPU quota, on a processor with the
vector instructions they need, when at least as many threads as cores are requested. We have measured
them only on the i9. They also stop at 1 GiB of output: a larger result is abandoned part-way and
decoded again by the 0.5.27 method. Elsewhere, 0.5.27's method is what runs.

*Update (24 December 2026).* [mibz2 0.5.36](https://github.com/lmmx/mibz2/releases/tag/v0.5.36) removes the 1 GiB limit: the buffer grows and the decoding carries on, so a large output is decoded once. On the i9, eight copies of the Wikidata file, a 1.68 GB output, took 0.64 of 0.5.35's time for the whole run at ten threads (0.633 to 0.647) and 0.49 for the call alone (0.483 to 0.491). The 839 MB output, which already fitted, is unchanged. The same fault had been costing smaller files that expand more than the call first allows for, and two highly repetitive test files now take 0.60 and 0.53 of the time ([the comparison](https://github.com/lmmx/mibz2/blob/d652c00752d669ac548e3b5a5b9dbfed803ae370/frontier/deltas/2026-12-24-contiguous-large-output-landed.md)).

Python callers had one more copy to lose, because the result must be a Python `bytes` object. Since
0.5.28 the decoded output is moved into that object a piece at a time, and its old memory is released
as it goes. Peak memory for the 210 MB output fell from 436 to 241 MiB on one thread. Since 0.5.29 up
to four threads do the moving, which took 20% off the time at four threads. Both were measured on a
virtual machine.

## 4. What is left once every thread writes in place?

By 0.5.33 nearly all of this file's finished text is written only once, by as many threads as there
are cores. The kernel still supplies every page. To find what that costs, we changed it and nothing else.

The experiment used one program and one way into the decoder, on a virtual machine with four virtual CPUs.
It decoded the same file repeatedly, either into a new buffer each time or into one the caller had
kept, whose pages were therefore already present. The code was a development version from just after
0.5.34, made to use the direct route with four workers. This is research, not something a release offers.

We ran it in two builds of the program. On the 839 MB output, repeat calls took 346 and 338 ms with
a new buffer, and 272 and 271 ms with the kept one. A second file, of 1,200 blocks that are all
different, saved about the same: 75 and 71 ms a call.

The kernel's own accounting agrees. Processor time spent inside the kernel fell from between 310 and
340 ms a call to between 14 and 18. That is summed over four workers, so about 80 ms on each,
which is close to the saving on the clock. A fresh buffer also costs another 30 to 35 ms after the
call has returned, when the caller frees it. A kept buffer defers that until the program has finished
with it.

This establishes that on that machine about 70 ms of each call belongs to the memory and not to the
decoder. A separate experiment on a slower virtual machine made the pages present before a first call
and saved 132 and 160 ms of about 670, again around a fifth. Neither result says what the figure is on the i9. A page fault usually costs more inside a virtual machine
than on bare hardware, so we expect less there, and we have not made the matched measurement.

<aside class="il-gloss" markdown>**Could the pages be made cheaper instead?** Linux can be asked to
[supply a range of pages in one request](https://man7.org/linux/man-pages/man2/madvise.2.html), which
saves the separate interruptions. Asking for one block's pages at a time recovered roughly 10
of the 70 ms, since every page must still be zeroed. Smaller requests of 128 KiB, tried on the slower
machine, took 5 to 11% off the whole call on Wikidata. Asking for pages of 2 MB in place of 4 kB made a
one-thread decode about 22% slower.</aside>

## 5. Why not simply let the caller supply the buffer?

A kept buffer needs the caller to own it, and the smallest interface for that is a function that
decodes into a slice, a fixed range of memory the caller passes in. We tried that function on six
different files, of 250 to 700 MB decoded, one after another on the virtual machine. The caller kept the first output and offered
it for the next file. When a file did not fit, it was decoded into a new buffer, and that one was kept.

Reuse does not depend on the files being alike. With 1 GiB of room from the start, the sequence took
10 to 16% less time in total than with a fresh buffer for each file, in every order we tried. The first
file gained nothing measurable, since its pages were new either way.

The order mattered a great deal when the buffer started small. With the largest file first, the gain
was still there. With the smallest first, so that every file outgrew the last, the sequence took
**about 65% longer** than using fresh buffers. A slice cannot grow, and the length of the output is not known
in advance. The decoder fills the buffer, finds that the next block does not fit, discards the work and
starts again.

For that reason we have not proposed the function for mibz2. A useful interface has to let the buffer grow and the
decode carry on from where it stopped, and growing has costs of its own that we have not yet measured.

## 6. Isn't lending the blocks faster still?

mibz2 has a second way to deliver output, described in
[Decoding a compressed file held in memory one block at a time](2026-12-17-in-memory-reader-one-block-at-a-time.md).
It lends the caller each finished block in turn and then reuses that block's memory for a later one. A few
dozen block-sized buffers serve the whole file, so after the first few blocks it writes to pages that
are already present.

It is tempting to set its throughput beside the figures above and call the difference the price of
memory. That would be a mistake, because the two calls do different jobs. One returns a single
contiguous result that the caller owns and can index, search or keep. The other shows the caller every
byte once and keeps nothing. They also divide the work among threads differently. A gap between their
speeds mixes all of these, which is why the experiment in section 4 changed only the pages. A
throughput quoted for a decompressor means little until it says which of the two jobs was timed.

## 7. What to do with this, and what is open

For a program that decodes a file and needs all of it at once, a fresh buffer is the right choice.
Its pages have to come from somewhere, and a buffer of the caller's own would be just as new the
first time.

If each byte is needed only once and in order, as in parsing, hashing or forwarding, the better course is
to borrow the blocks and never assemble the output. The cost of a large result is then not reduced but
avoided.

Keeping a buffer pays in the case between: a long-running program that needs one contiguous result
after another, where there is room for the largest. mibz2's whole-output call cannot do this today.
A Rust program can come close by clearing a vector, which
[keeps its memory](https://doc.rust-lang.org/std/vec/struct.Vec.html#method.clear), and reading the
next file into it with `read_to_end` from one of the readers. That copies each block once, and we have not measured
how the two costs compare. The price of any kept buffer is that the memory stays occupied between
calls.

The same question can be put to any program whose workers fill a large result, whether it decodes
images, loads tables or parses logs. Earlier we found that
[clearing a buffer before filling it](2026-11-28-stop-zeroing-the-buffer-direct-decode.md) was a
hidden pass over memory in our own code. This one is in the kernel's, where a profile of the program's own functions
can miss it. Two measurements reveal it: the share of processor time spent in
the kernel, and whether there is about one page fault for each page of output. If both are high and
one thread does the writing, adding threads to the computation will not help.

Three things are still unknown. The first is the matched cost on the i9. An experiment
on that machine tested only the cheaper way of requesting pages, a block at a time, and it made the call 3 to
4% slower there, so it does not settle this. The second is whether a buffer that grows can keep the
gain across files of rising size. The third is what giving up at 1 GiB costs
on real files larger than that. (0.5.36 has since removed that limit; the update in section 3 gives what
it had cost on eight copies of this file. A single real file that large has still not been measured in a matched comparison. [A later post](2026-12-26-outgrowing-the-output-buffer.md) explains how the buffer grows.)

---

**Sources:**

- Released comparisons of the call alone on the 839 MB output, one archive per release: [`bench/release-decode-parallel-x4/`](https://github.com/lmmx/mibz2/tree/908b157b4809/bench/release-decode-parallel-x4). Readbacks: [0.5.31](https://github.com/lmmx/mibz2/blob/908b157b4809/frontier/deltas/2026-12-16-release-0-5-31-x4-unrestricted.md), [0.5.32](https://github.com/lmmx/mibz2/blob/908b157b4809/frontier/deltas/2026-12-17-release-0-5-32-x4-released.md), [0.5.33](https://github.com/lmmx/mibz2/blob/908b157b4809/frontier/deltas/2026-12-17-release-0-5-33-x4-released.md), [0.5.34](https://github.com/lmmx/mibz2/blob/908b157b4809/frontier/deltas/2026-12-21-release-0-5-34-history-readback.md), [0.5.35](https://github.com/lmmx/mibz2/blob/decf98cffda466a401dbb7cdfcd8059c46e96ded/frontier/deltas/2026-12-22-release-0-5-35-history-readback.md) ([its pre-release comparison](https://github.com/lmmx/mibz2/blob/decf98cffda466a401dbb7cdfcd8059c46e96ded/frontier/deltas/2026-12-21-release-0535-gate-b-r2-readback.md)).
- The whole-run records on the 210 MB output for 0.5.26 and 0.5.27: [`bench/release-decode-parallel/`](https://github.com/lmmx/mibz2/tree/908b157b4809/bench/release-decode-parallel). The [0.5.26 readback](https://github.com/lmmx/mibz2/blob/908b157b4809/frontier/deltas/2026-12-14-release-0-5-26-decode-parallel-fail.md) has the cost on text, and the [0.5.27 screen](https://github.com/lmmx/mibz2/blob/908b157b4809/frontier/deltas/2026-12-14-whole-output-parallel-placement-readback.md) the cost at four threads.
- The finding that a different decoder returned the output no sooner: [readback, 14 December](https://github.com/lmmx/mibz2/blob/908b157b4809/frontier/deltas/2026-12-14-pool-adaptive-dispatch-readback.md).
- The blocks that take the deferred route and the bytes they hold, the experiment on the slower virtual machine, and the 128 KiB requests: [research journal, 22 December](https://github.com/lmmx/mibz2/blob/79d45962b0d8e77739f75e0ea83cafea92ad0f3e/docs/journal/2026-12-22-first-call-output-memory.md).
- The test of writing new memory with one to four threads: [program](https://github.com/lmmx/mibz2/blob/908b157b4809/research/composition-probes/whole-output-parallel-placement/fault_scaling.rs) and [results](https://github.com/lmmx/mibz2/blob/908b157b4809/research/composition-probes/whole-output-parallel-placement/results/vm-fault-scaling.txt).
- The page-request experiment on the i9: [result](https://github.com/lmmx/mibz2/blob/9050cb757794491e4f011f583ff318ce4f5c75ff/frontier/deltas/2026-12-22-fresh-output-matched.md).
- The virtual-machine research: [the one-thread measurement](https://github.com/lmmx/mibz2/blob/b34494a18dfabe6a624f9ab4e6399d53b19a3e40/docs/journal/2026-12-22-output-memory-is-the-lever.md), [the matched runs and the sequence of files](https://github.com/lmmx/mibz2/blob/b34494a18dfabe6a624f9ab4e6399d53b19a3e40/docs/journal/2026-12-22-fresh-output-matched.md), and [their raw results](https://github.com/lmmx/mibz2/tree/b34494a18dfabe6a624f9ab4e6399d53b19a3e40/research/whole-output-provisioning/r2/results).
- The changes: [#3294](https://github.com/lmmx/mibz2/pull/3294) (0.5.26), [#3366](https://github.com/lmmx/mibz2/pull/3366) (0.5.27), [#3528](https://github.com/lmmx/mibz2/pull/3528) (0.5.31), [#3577](https://github.com/lmmx/mibz2/pull/3577) (0.5.32) and [#3612](https://github.com/lmmx/mibz2/pull/3612) (0.5.33). The code at 0.5.34: [`src/whole.rs`](https://github.com/lmmx/mibz2/blob/v0.5.34/src/whole.rs) and [`src/placed/contiguous.rs`](https://github.com/lmmx/mibz2/blob/v0.5.34/src/placed/contiguous.rs).
