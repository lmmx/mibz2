---
description: "Stage 6 of mibz2: the tour's chase across the compressed permutation, 12-lane memory-level parallelism, Lean tourLength theorem, i9 cost decomposition, and levers tried."
---

# 6. The tour's chase

To undo bzip2's sort, a decoder has to visit the rows of the sorted block in the order of the text. mibz2 shortens that walk first: it keeps about one row in eight of a typical Wikidata block and stores, for each kept row, the next one to visit and the word to write on the way. Once [wiring](wiring.md) has laid this compressed permutation $\Psi_m$ out as the `4 B × m` links array, the decoder must traverse it in cycle order to learn the exact sequence of return-word codes that spell the block. This stage—the tour's chase—is where memory-level parallelism lives inside Open. Just as mibz2's general-purpose fallback runs [32 couriers in parallel](../concepts/couriers.md) over the full T-vector, Open's chase plants anchor flags across the retained rows and runs interleaved pointer-chasing lanes in lockstep (twelve on almost every Wikidata block since v0.5.35, eight otherwise), recording each step's 16-bit word code into compact tour pages for [spelling](spelling.md).

<!-- stages:begin chase-summary -->
| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |
|---|---|
| **Abstract count** | `m` — 26,567,581 total (mean 114,024/block, CV 0.288) |
| **Fitted unit price** | i9 2.69 (1T) / 3.09 (10T) ns/row ($R^2=0.973$) |
| **i9 cycle share (1T)** | **12.6%** (759.2 M cycles, 0.905 cyc/B, IPC 1.21) |
| **i9 cycle share (10T stream / direct)** | **14.2%** / **11.5%** |
| **i9 Top-Down L1 (1T default)** | Ret 40.1% · BadSpec 3.8% · FE 1.0% · BE 55.1% |
| **i9 planner headroom** | **78.6 ms** 1T (1.25→0.51 ns/row) / **48.6 ms** 10T CPU (1.39→0.93 ns/row; [#3759](https://github.com/lmmx/mibz2/pull/3759)) |
| **Atlas role** | **Consumer** |
<!-- stages:end chase-summary -->

The times and counters in this table were measured on v0.5.33-era builds, whose chase ran eight lanes on every block. This page has no such figures for the 12-lane kernel yet.

## What the stage does

### The tour, and the two jobs it is split into

[Induction](induction.md) has already dealt with most of the block. Of the $n$ rows of the sorted block it keeps $m$, and it gives each kept row a **return word**: the bytes that the ordinary row-by-row walk would write after leaving that row and before reaching a kept row again. [Wiring](wiring.md) then stores one 4-byte link per kept row. The low bits of `links[row]` hold the next kept row, and the high bits hold a code, which is the number of the return word to write on the way there.

Following those links from the row that opens the text, until every kept row has been visited once, is the **tour**. It is one cycle of $m$ hops, and the words met along it, in order, are the decoded block. mibz2 divides the work into two passes:

- **Chasing**, this stage, follows the links and records only the codes, two bytes each. Every hop needs the row number that the hop before it loaded, so this is the part that waits for memory.
- **[Spelling](spelling.md)**, the next stage, reads the recorded codes in order and copies out the words. It has the whole sequence in front of it, so no copy waits for a link.

This page follows one real block throughout: block 1 of the Wikidata corpus, the one in [chapter 13 of the film](../concepts/film.md#wikidata). It has 899,931 rows. Induction joins ribbons of rows 11,215 times and leaves 89,874 kept rows, so the tour takes 89,874 hops where the ordinary walk takes 899,931 steps, and its links fill 351 KiB where a table for every row would fill 3.6 MB.

### One tour cut into 96 segments

A walk can start at any kept row, but where it will be in the text is not known until the tour is complete. The chase therefore starts in many places and sorts out their order afterwards. `Arena::chase_pages` picks $N = 96$ **anchors**, evenly spaced by row number from the row `root` at which the text opens:

$$
a_i = \Bigl(\mathrm{root} + \Bigl\lfloor \frac{i\,m}{96} \Bigr\rfloor\Bigr) \bmod m, \qquad 0 \le i < 96.
$$

In the example `root` is row 35,272, and the next anchors are rows 36,208, 37,144 and 38,080. Segment $i$ is the stretch of the tour from $a_i$ up to the next anchor that the walk meets, whichever that is. Together the 96 segments cover the cycle exactly once.

Even spacing in row numbers is not even spacing along the tour, because neighbouring rows can be far apart in the text. The segments of the example average 936 hops, but the shortest has 3 and the longest 4,557.

To mark an anchor, the chase saves its link and puts a **sentinel** in its place: a link that points back at the anchor itself and carries the reserved code `stop`, which no word uses (32,767 when a row index takes 17 bits, 16,383 when it takes 18). The saved links are put back before the stage returns.

### How a lane finishes, and what it does next

Each segment is walked by a **lane**, whose whole state is the link it loaded last. A lane starts from an anchor's saved link, and a hop does three things: it stores the code half of the link, isolates the row half, and loads the link at that row.

The lanes take turns, one hop each, for a **quantum** of 32 hops. Only then does the kernel look at how they fared. The 32 codes of each lane go to the end of its segment's list of **tour pages**, which hold 256 codes each, and a lane that has loaded a sentinel is finished. The sentinel's row number says which anchor it ran into, and hence which segment follows this one, and that is noted in `follower`. The lane is then given the next unwalked segment, in order of number, until all 96 have been handed out.

Testing once per quantum keeps the inner loop free of branches that depend on the data. The price is that a finished lane keeps hopping until the quantum ends, as does a lane for which no segment is left. It does no harm, since the sentinel leads back to itself and the surplus codes are dropped, but the turns are spent. For the example, the assignment rule gives 309 rounds of twelve lanes, or 118,656 turns for 89,874 hops.

<!-- stages:begin chase-lanes-svg -->
<figure class="bf-fig">
<p class="bf-title">Twelve lanes walk the film's block: 89,874 hops in 96 segments</p>
<svg viewBox="0 0 720 342" role="img" aria-label="Above, twelve lanes over 309 rounds, each walking one segment after another. Below, the same 96 segments joined in the order of the text. The four longest segments, 20, 68, 74, 94, are marked in both.">
<text x="60" y="16" class="bf-ts">As walked: 309 rounds of 32 hops a lane</text>
<text x="52" y="39" text-anchor="end" class="bf-tm">lane 0</text>
<text x="52" y="56" text-anchor="end" class="bf-tm">lane 1</text>
<text x="52" y="73" text-anchor="end" class="bf-tm">lane 2</text>
<text x="52" y="90" text-anchor="end" class="bf-tm">lane 3</text>
<text x="52" y="107" text-anchor="end" class="bf-tm">lane 4</text>
<text x="52" y="124" text-anchor="end" class="bf-tm">lane 5</text>
<text x="52" y="141" text-anchor="end" class="bf-tm">lane 6</text>
<text x="52" y="158" text-anchor="end" class="bf-tm">lane 7</text>
<text x="52" y="175" text-anchor="end" class="bf-tm">lane 8</text>
<text x="52" y="192" text-anchor="end" class="bf-tm">lane 9</text>
<text x="52" y="209" text-anchor="end" class="bf-tm">lane 10</text>
<text x="52" y="226" text-anchor="end" class="bf-tm">lane 11</text>
<rect x="60.0" y="28" width="5.3" height="13" fill="var(--bf-vz-axis)"><title>segment 0: 80 hops, lane 0, rounds 1 to 3</title></rect>
<rect x="60.0" y="45" width="95.5" height="13" fill="var(--bf-vz-axis)"><title>segment 1: 1,462 hops, lane 1, rounds 1 to 46</title></rect>
<rect x="60.0" y="62" width="51.4" height="13" fill="var(--bf-vz-axis)"><title>segment 2: 770 hops, lane 2, rounds 1 to 25</title></rect>
<rect x="60.0" y="79" width="160.5" height="13" fill="var(--bf-vz-axis)"><title>segment 3: 2,443 hops, lane 3, rounds 1 to 77</title></rect>
<rect x="60.0" y="96" width="124.8" height="13" fill="var(--bf-vz-axis)"><title>segment 4: 1,894 hops, lane 4, rounds 1 to 60</title></rect>
<rect x="60.0" y="113" width="147.9" height="13" fill="var(--bf-vz-axis)"><title>segment 5: 2,272 hops, lane 5, rounds 1 to 71</title></rect>
<rect x="60.0" y="130" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 6: 229 hops, lane 6, rounds 1 to 8</title></rect>
<rect x="60.0" y="147" width="101.8" height="13" fill="var(--bf-vz-axis)"><title>segment 7: 1,561 hops, lane 7, rounds 1 to 49</title></rect>
<rect x="60.0" y="164" width="196.1" height="13" fill="var(--bf-vz-axis)"><title>segment 8: 3,005 hops, lane 8, rounds 1 to 94</title></rect>
<rect x="60.0" y="181" width="26.3" height="13" fill="var(--bf-vz-axis)"><title>segment 9: 409 hops, lane 9, rounds 1 to 13</title></rect>
<rect x="60.0" y="198" width="20.0" height="13" fill="var(--bf-vz-axis)"><title>segment 10: 296 hops, lane 10, rounds 1 to 10</title></rect>
<rect x="60.0" y="215" width="1.1" height="13" fill="var(--bf-vz-axis)"><title>segment 11: 19 hops, lane 11, rounds 1 to 1</title></rect>
<rect x="62.1" y="215" width="32.6" height="13" fill="var(--bf-vz-axis)"><title>segment 12: 493 hops, lane 11, rounds 2 to 17</title></rect>
<rect x="66.3" y="28" width="28.4" height="13" fill="var(--bf-vz-axis)"><title>segment 13: 438 hops, lane 0, rounds 4 to 17</title></rect>
<rect x="76.8" y="130" width="80.8" height="13" fill="var(--bf-vz-axis)"><title>segment 14: 1,230 hops, lane 6, rounds 9 to 47</title></rect>
<rect x="81.0" y="198" width="76.6" height="13" fill="var(--bf-vz-axis)"><title>segment 15: 1,170 hops, lane 10, rounds 11 to 47</title></rect>
<rect x="87.3" y="181" width="74.5" height="13" fill="var(--bf-vz-axis)"><title>segment 16: 1,144 hops, lane 9, rounds 14 to 49</title></rect>
<rect x="95.7" y="28" width="32.6" height="13" fill="var(--bf-vz-axis)"><title>segment 17: 495 hops, lane 0, rounds 18 to 33</title></rect>
<rect x="95.7" y="215" width="26.3" height="13" fill="var(--bf-vz-axis)"><title>segment 18: 388 hops, lane 11, rounds 18 to 30</title></rect>
<rect x="112.4" y="62" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 19: 255 hops, lane 2, rounds 26 to 33</title></rect>
<rect x="122.9" y="215" width="231.8" height="13" fill="var(--bf-vz-1)"><title>segment 20: 3,532 hops, lane 11, rounds 31 to 141</title></rect>
<text x="239.3" y="225.5" text-anchor="middle" fill="var(--bf-vz-1-ink)" font-size="11" font-weight="600" pointer-events="none">20</text>
<rect x="129.2" y="28" width="49.3" height="13" fill="var(--bf-vz-axis)"><title>segment 21: 756 hops, lane 0, rounds 34 to 57</title></rect>
<rect x="129.2" y="62" width="11.6" height="13" fill="var(--bf-vz-axis)"><title>segment 22: 180 hops, lane 2, rounds 34 to 39</title></rect>
<rect x="141.8" y="62" width="164.7" height="13" fill="var(--bf-vz-axis)"><title>segment 23: 2,512 hops, lane 2, rounds 40 to 118</title></rect>
<rect x="156.5" y="45" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 24: 243 hops, lane 1, rounds 47 to 54</title></rect>
<rect x="158.6" y="130" width="5.3" height="13" fill="var(--bf-vz-axis)"><title>segment 25: 96 hops, lane 6, rounds 48 to 50</title></rect>
<rect x="158.6" y="198" width="40.9" height="13" fill="var(--bf-vz-axis)"><title>segment 26: 620 hops, lane 10, rounds 48 to 67</title></rect>
<rect x="162.8" y="147" width="101.8" height="13" fill="var(--bf-vz-axis)"><title>segment 27: 1,537 hops, lane 7, rounds 50 to 98</title></rect>
<rect x="162.8" y="181" width="5.3" height="13" fill="var(--bf-vz-axis)"><title>segment 28: 80 hops, lane 9, rounds 50 to 52</title></rect>
<rect x="164.9" y="130" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 29: 250 hops, lane 6, rounds 51 to 58</title></rect>
<rect x="169.0" y="181" width="47.2" height="13" fill="var(--bf-vz-axis)"><title>segment 30: 724 hops, lane 9, rounds 53 to 75</title></rect>
<rect x="173.2" y="45" width="162.6" height="13" fill="var(--bf-vz-axis)"><title>segment 31: 2,490 hops, lane 1, rounds 55 to 132</title></rect>
<rect x="179.5" y="28" width="13.7" height="13" fill="var(--bf-vz-axis)"><title>segment 32: 211 hops, lane 0, rounds 58 to 64</title></rect>
<rect x="181.6" y="130" width="11.6" height="13" fill="var(--bf-vz-axis)"><title>segment 33: 162 hops, lane 6, rounds 59 to 64</title></rect>
<rect x="185.8" y="96" width="22.1" height="13" fill="var(--bf-vz-axis)"><title>segment 34: 321 hops, lane 4, rounds 61 to 71</title></rect>
<rect x="194.2" y="28" width="70.3" height="13" fill="var(--bf-vz-axis)"><title>segment 35: 1,084 hops, lane 0, rounds 65 to 98</title></rect>
<rect x="194.2" y="130" width="30.5" height="13" fill="var(--bf-vz-axis)"><title>segment 36: 471 hops, lane 6, rounds 65 to 79</title></rect>
<rect x="200.5" y="198" width="13.7" height="13" fill="var(--bf-vz-axis)"><title>segment 37: 211 hops, lane 10, rounds 68 to 74</title></rect>
<rect x="208.9" y="96" width="64.0" height="13" fill="var(--bf-vz-axis)"><title>segment 38: 968 hops, lane 4, rounds 72 to 102</title></rect>
<rect x="208.9" y="113" width="57.7" height="13" fill="var(--bf-vz-axis)"><title>segment 39: 866 hops, lane 5, rounds 72 to 99</title></rect>
<rect x="215.2" y="198" width="103.9" height="13" fill="var(--bf-vz-axis)"><title>segment 40: 1,593 hops, lane 10, rounds 75 to 124</title></rect>
<rect x="217.3" y="181" width="11.6" height="13" fill="var(--bf-vz-axis)"><title>segment 41: 170 hops, lane 9, rounds 76 to 81</title></rect>
<rect x="221.5" y="79" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 42: 246 hops, lane 3, rounds 78 to 85</title></rect>
<rect x="225.7" y="130" width="11.6" height="13" fill="var(--bf-vz-axis)"><title>segment 43: 172 hops, lane 6, rounds 80 to 85</title></rect>
<rect x="229.9" y="181" width="47.2" height="13" fill="var(--bf-vz-axis)"><title>segment 44: 724 hops, lane 9, rounds 82 to 104</title></rect>
<rect x="238.3" y="79" width="20.0" height="13" fill="var(--bf-vz-axis)"><title>segment 45: 309 hops, lane 3, rounds 86 to 95</title></rect>
<rect x="238.3" y="130" width="11.6" height="13" fill="var(--bf-vz-axis)"><title>segment 46: 188 hops, lane 6, rounds 86 to 91</title></rect>
<rect x="250.8" y="130" width="36.7" height="13" fill="var(--bf-vz-axis)"><title>segment 47: 566 hops, lane 6, rounds 92 to 109</title></rect>
<rect x="257.1" y="164" width="7.4" height="13" fill="var(--bf-vz-axis)"><title>segment 48: 120 hops, lane 8, rounds 95 to 98</title></rect>
<rect x="259.2" y="79" width="47.2" height="13" fill="var(--bf-vz-axis)"><title>segment 49: 709 hops, lane 3, rounds 96 to 118</title></rect>
<rect x="265.5" y="28" width="114.3" height="13" fill="var(--bf-vz-axis)"><title>segment 50: 1,750 hops, lane 0, rounds 99 to 153</title></rect>
<rect x="265.5" y="147" width="217.1" height="13" fill="var(--bf-vz-axis)"><title>segment 51: 3,307 hops, lane 7, rounds 99 to 202</title></rect>
<rect x="265.5" y="164" width="3.2" height="13" fill="var(--bf-vz-axis)"><title>segment 52: 43 hops, lane 8, rounds 99 to 100</title></rect>
<rect x="267.6" y="113" width="1.1" height="13" fill="var(--bf-vz-axis)"><title>segment 53: 31 hops, lane 5, rounds 100 to 100</title></rect>
<rect x="269.7" y="113" width="87.1" height="13" fill="var(--bf-vz-axis)"><title>segment 54: 1,313 hops, lane 5, rounds 101 to 142</title></rect>
<rect x="269.7" y="164" width="5.3" height="13" fill="var(--bf-vz-axis)"><title>segment 55: 68 hops, lane 8, rounds 101 to 103</title></rect>
<rect x="273.9" y="96" width="11.6" height="13" fill="var(--bf-vz-axis)"><title>segment 56: 188 hops, lane 4, rounds 103 to 108</title></rect>
<rect x="276.0" y="164" width="11.6" height="13" fill="var(--bf-vz-axis)"><title>segment 57: 192 hops, lane 8, rounds 104 to 109</title></rect>
<rect x="278.1" y="181" width="66.1" height="13" fill="var(--bf-vz-axis)"><title>segment 58: 1,000 hops, lane 9, rounds 105 to 136</title></rect>
<rect x="286.5" y="96" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 59: 233 hops, lane 4, rounds 109 to 116</title></rect>
<rect x="288.6" y="130" width="76.6" height="13" fill="var(--bf-vz-axis)"><title>segment 60: 1,158 hops, lane 6, rounds 110 to 146</title></rect>
<rect x="288.6" y="164" width="129.0" height="13" fill="var(--bf-vz-axis)"><title>segment 61: 1,984 hops, lane 8, rounds 110 to 171</title></rect>
<rect x="303.3" y="96" width="26.3" height="13" fill="var(--bf-vz-axis)"><title>segment 62: 394 hops, lane 4, rounds 117 to 129</title></rect>
<rect x="307.5" y="62" width="5.3" height="13" fill="var(--bf-vz-axis)"><title>segment 63: 81 hops, lane 2, rounds 119 to 121</title></rect>
<rect x="307.5" y="79" width="20.0" height="13" fill="var(--bf-vz-axis)"><title>segment 64: 300 hops, lane 3, rounds 119 to 128</title></rect>
<rect x="313.7" y="62" width="57.7" height="13" fill="var(--bf-vz-axis)"><title>segment 65: 895 hops, lane 2, rounds 122 to 149</title></rect>
<rect x="320.0" y="198" width="72.4" height="13" fill="var(--bf-vz-axis)"><title>segment 66: 1,114 hops, lane 10, rounds 125 to 159</title></rect>
<rect x="328.4" y="79" width="26.3" height="13" fill="var(--bf-vz-axis)"><title>segment 67: 388 hops, lane 3, rounds 129 to 141</title></rect>
<rect x="330.5" y="96" width="221.3" height="13" fill="var(--bf-vz-2)"><title>segment 68: 3,372 hops, lane 4, rounds 130 to 235</title></rect>
<text x="441.7" y="106.5" text-anchor="middle" fill="var(--bf-vz-2-ink)" font-size="11" font-weight="600" pointer-events="none">68</text>
<rect x="336.8" y="45" width="114.3" height="13" fill="var(--bf-vz-axis)"><title>segment 69: 1,745 hops, lane 1, rounds 133 to 187</title></rect>
<rect x="345.2" y="181" width="49.3" height="13" fill="var(--bf-vz-axis)"><title>segment 70: 755 hops, lane 9, rounds 137 to 160</title></rect>
<rect x="355.7" y="79" width="108.0" height="13" fill="var(--bf-vz-axis)"><title>segment 71: 1,642 hops, lane 3, rounds 142 to 193</title></rect>
<rect x="355.7" y="215" width="26.3" height="13" fill="var(--bf-vz-axis)"><title>segment 72: 414 hops, lane 11, rounds 142 to 154</title></rect>
<rect x="357.8" y="113" width="7.4" height="13" fill="var(--bf-vz-axis)"><title>segment 73: 99 hops, lane 5, rounds 143 to 146</title></rect>
<rect x="366.2" y="113" width="298.9" height="13" fill="var(--bf-vz-3)"><title>segment 74: 4,557 hops, lane 5, rounds 147 to 289</title></rect>
<text x="516.1" y="123.5" text-anchor="middle" fill="var(--bf-vz-3-ink)" font-size="11" font-weight="600" pointer-events="none">74</text>
<rect x="366.2" y="130" width="61.9" height="13" fill="var(--bf-vz-axis)"><title>segment 75: 945 hops, lane 6, rounds 147 to 176</title></rect>
<rect x="372.5" y="62" width="22.1" height="13" fill="var(--bf-vz-axis)"><title>segment 76: 352 hops, lane 2, rounds 150 to 160</title></rect>
<rect x="380.9" y="28" width="17.9" height="13" fill="var(--bf-vz-axis)"><title>segment 77: 286 hops, lane 0, rounds 154 to 162</title></rect>
<rect x="383.0" y="215" width="93.4" height="13" fill="var(--bf-vz-axis)"><title>segment 78: 1,425 hops, lane 11, rounds 155 to 199</title></rect>
<rect x="393.4" y="198" width="45.1" height="13" fill="var(--bf-vz-axis)"><title>segment 79: 682 hops, lane 10, rounds 160 to 181</title></rect>
<rect x="395.5" y="62" width="1.1" height="13" fill="var(--bf-vz-axis)"><title>segment 80: 10 hops, lane 2, rounds 161 to 161</title></rect>
<rect x="395.5" y="181" width="76.6" height="13" fill="var(--bf-vz-axis)"><title>segment 81: 1,165 hops, lane 9, rounds 161 to 197</title></rect>
<rect x="397.6" y="62" width="122.7" height="13" fill="var(--bf-vz-axis)"><title>segment 82: 1,858 hops, lane 2, rounds 162 to 220</title></rect>
<rect x="399.7" y="28" width="5.3" height="13" fill="var(--bf-vz-axis)"><title>segment 83: 96 hops, lane 0, rounds 163 to 165</title></rect>
<rect x="406.0" y="28" width="194.0" height="13" fill="var(--bf-vz-axis)"><title>segment 84: 2,964 hops, lane 0, rounds 166 to 258</title></rect>
<rect x="418.6" y="164" width="1.1" height="13" fill="var(--bf-vz-axis)"><title>segment 85: 3 hops, lane 8, rounds 172 to 172</title></rect>
<rect x="420.7" y="164" width="38.8" height="13" fill="var(--bf-vz-axis)"><title>segment 86: 602 hops, lane 8, rounds 173 to 191</title></rect>
<rect x="429.1" y="130" width="17.9" height="13" fill="var(--bf-vz-axis)"><title>segment 87: 261 hops, lane 6, rounds 177 to 185</title></rect>
<rect x="439.6" y="198" width="80.8" height="13" fill="var(--bf-vz-axis)"><title>segment 88: 1,244 hops, lane 10, rounds 182 to 220</title></rect>
<rect x="448.0" y="130" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 89: 238 hops, lane 6, rounds 186 to 193</title></rect>
<rect x="452.2" y="45" width="126.9" height="13" fill="var(--bf-vz-axis)"><title>segment 90: 1,931 hops, lane 1, rounds 188 to 248</title></rect>
<rect x="460.5" y="164" width="13.7" height="13" fill="var(--bf-vz-axis)"><title>segment 91: 224 hops, lane 8, rounds 192 to 198</title></rect>
<rect x="464.7" y="79" width="34.7" height="13" fill="var(--bf-vz-axis)"><title>segment 92: 519 hops, lane 3, rounds 194 to 210</title></rect>
<rect x="464.7" y="130" width="135.3" height="13" fill="var(--bf-vz-axis)"><title>segment 93: 2,063 hops, lane 6, rounds 194 to 258</title></rect>
<rect x="473.1" y="181" width="233.9" height="13" fill="var(--bf-vz-4)"><title>segment 94: 3,577 hops, lane 9, rounds 198 to 309</title></rect>
<text x="590.6" y="191.5" text-anchor="middle" fill="var(--bf-vz-4-ink)" font-size="11" font-weight="600" pointer-events="none">94</text>
<rect x="475.2" y="164" width="15.8" height="13" fill="var(--bf-vz-axis)"><title>segment 95: 242 hops, lane 8, rounds 199 to 206</title></rect>
<text x="60" y="244" class="bf-tm">round 1</text>
<text x="708" y="244" text-anchor="end" class="bf-tm">round 309</text>
<text x="60" y="284" class="bf-ts">As joined: the order of the text</text>
<rect x="60.0" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 0: number 1 in the text, 80 hops</title></rect>
<rect x="60.6" y="294" width="3.9" height="22" fill="var(--bf-vz-axis)"><title>segment 79: number 2 in the text, 682 hops</title></rect>
<rect x="65.5" y="294" width="31.9" height="22" fill="var(--bf-vz-3)"><title>segment 74: number 3 in the text, 4,557 hops</title></rect>
<text x="81.9" y="309.0" text-anchor="middle" fill="var(--bf-vz-3-ink)" font-size="11" font-weight="600" pointer-events="none">74</text>
<rect x="98.4" y="294" width="13.3" height="22" fill="var(--bf-vz-axis)"><title>segment 61: number 4 in the text, 1,984 hops</title></rect>
<rect x="112.7" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 33: number 5 in the text, 162 hops</title></rect>
<rect x="113.8" y="294" width="4.2" height="22" fill="var(--bf-vz-axis)"><title>segment 30: number 6 in the text, 724 hops</title></rect>
<rect x="119.0" y="294" width="15.4" height="22" fill="var(--bf-vz-axis)"><title>segment 5: number 7 in the text, 2,272 hops</title></rect>
<rect x="135.4" y="294" width="9.5" height="22" fill="var(--bf-vz-axis)"><title>segment 1: number 8 in the text, 1,462 hops</title></rect>
<rect x="146.0" y="294" width="1.8" height="22" fill="var(--bf-vz-axis)"><title>segment 67: number 9 in the text, 388 hops</title></rect>
<rect x="148.8" y="294" width="1.1" height="22" fill="var(--bf-vz-axis)"><title>segment 10: number 10 in the text, 296 hops</title></rect>
<rect x="150.9" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 85: number 11 in the text, 3 hops</title></rect>
<rect x="150.9" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 63: number 12 in the text, 81 hops</title></rect>
<rect x="151.5" y="294" width="7.2" height="22" fill="var(--bf-vz-axis)"><title>segment 16: number 13 in the text, 1,144 hops</title></rect>
<rect x="159.8" y="294" width="4.2" height="22" fill="var(--bf-vz-axis)"><title>segment 44: number 14 in the text, 724 hops</title></rect>
<rect x="165.0" y="294" width="2.0" height="22" fill="var(--bf-vz-axis)"><title>segment 72: number 15 in the text, 414 hops</title></rect>
<rect x="168.0" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 48: number 16 in the text, 120 hops</title></rect>
<rect x="168.8" y="294" width="0.9" height="22" fill="var(--bf-vz-axis)"><title>segment 87: number 17 in the text, 261 hops</title></rect>
<rect x="170.7" y="294" width="0.8" height="22" fill="var(--bf-vz-axis)"><title>segment 42: number 18 in the text, 246 hops</title></rect>
<rect x="172.5" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 52: number 19 in the text, 43 hops</title></rect>
<rect x="172.8" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 53: number 20 in the text, 31 hops</title></rect>
<rect x="173.0" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 57: number 21 in the text, 192 hops</title></rect>
<rect x="174.4" y="294" width="7.4" height="22" fill="var(--bf-vz-axis)"><title>segment 15: number 22 in the text, 1,170 hops</title></rect>
<rect x="182.8" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 22: number 23 in the text, 180 hops</title></rect>
<rect x="184.1" y="294" width="2.2" height="22" fill="var(--bf-vz-axis)"><title>segment 13: number 24 in the text, 438 hops</title></rect>
<rect x="187.3" y="294" width="8.5" height="22" fill="var(--bf-vz-axis)"><title>segment 54: number 25 in the text, 1,313 hops</title></rect>
<rect x="196.8" y="294" width="22.8" height="22" fill="var(--bf-vz-axis)"><title>segment 51: number 26 in the text, 3,307 hops</title></rect>
<rect x="220.6" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 73: number 27 in the text, 99 hops</title></rect>
<rect x="221.3" y="294" width="2.7" height="22" fill="var(--bf-vz-axis)"><title>segment 92: number 28 in the text, 519 hops</title></rect>
<rect x="225.1" y="294" width="1.8" height="22" fill="var(--bf-vz-axis)"><title>segment 62: number 29 in the text, 394 hops</title></rect>
<rect x="227.9" y="294" width="10.1" height="22" fill="var(--bf-vz-axis)"><title>segment 27: number 30 in the text, 1,537 hops</title></rect>
<rect x="239.0" y="294" width="1.1" height="22" fill="var(--bf-vz-axis)"><title>segment 77: number 31 in the text, 286 hops</title></rect>
<rect x="241.0" y="294" width="20.7" height="22" fill="var(--bf-vz-axis)"><title>segment 8: number 32 in the text, 3,005 hops</title></rect>
<rect x="262.7" y="294" width="1.2" height="22" fill="var(--bf-vz-axis)"><title>segment 64: number 33 in the text, 300 hops</title></rect>
<rect x="264.9" y="294" width="0.7" height="22" fill="var(--bf-vz-axis)"><title>segment 89: number 34 in the text, 238 hops</title></rect>
<rect x="266.6" y="294" width="7.4" height="22" fill="var(--bf-vz-axis)"><title>segment 81: number 35 in the text, 1,165 hops</title></rect>
<rect x="275.0" y="294" width="24.5" height="22" fill="var(--bf-vz-1)"><title>segment 20: number 36 in the text, 3,532 hops</title></rect>
<text x="287.7" y="309.0" text-anchor="middle" fill="var(--bf-vz-1-ink)" font-size="11" font-weight="600" pointer-events="none">20</text>
<rect x="300.4" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 43: number 37 in the text, 172 hops</title></rect>
<rect x="301.7" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 11: number 38 in the text, 19 hops</title></rect>
<rect x="301.8" y="294" width="0.8" height="22" fill="var(--bf-vz-axis)"><title>segment 24: number 39 in the text, 243 hops</title></rect>
<rect x="303.6" y="294" width="1.3" height="22" fill="var(--bf-vz-axis)"><title>segment 34: number 40 in the text, 321 hops</title></rect>
<rect x="305.9" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 55: number 41 in the text, 68 hops</title></rect>
<rect x="306.4" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 37: number 42 in the text, 211 hops</title></rect>
<rect x="307.9" y="294" width="1.9" height="22" fill="var(--bf-vz-axis)"><title>segment 9: number 43 in the text, 409 hops</title></rect>
<rect x="310.9" y="294" width="3.3" height="22" fill="var(--bf-vz-axis)"><title>segment 86: number 44 in the text, 602 hops</title></rect>
<rect x="315.2" y="294" width="6.8" height="22" fill="var(--bf-vz-axis)"><title>segment 35: number 45 in the text, 1,084 hops</title></rect>
<rect x="323.0" y="294" width="3.1" height="22" fill="var(--bf-vz-axis)"><title>segment 47: number 46 in the text, 566 hops</title></rect>
<rect x="327.1" y="294" width="11.6" height="22" fill="var(--bf-vz-axis)"><title>segment 69: number 47 in the text, 1,745 hops</title></rect>
<rect x="339.7" y="294" width="4.1" height="22" fill="var(--bf-vz-axis)"><title>segment 49: number 48 in the text, 709 hops</title></rect>
<rect x="344.8" y="294" width="10.3" height="22" fill="var(--bf-vz-axis)"><title>segment 7: number 49 in the text, 1,561 hops</title></rect>
<rect x="356.0" y="294" width="7.3" height="22" fill="var(--bf-vz-axis)"><title>segment 60: number 50 in the text, 1,158 hops</title></rect>
<rect x="364.4" y="294" width="12.7" height="22" fill="var(--bf-vz-axis)"><title>segment 4: number 51 in the text, 1,894 hops</title></rect>
<rect x="378.0" y="294" width="0.7" height="22" fill="var(--bf-vz-axis)"><title>segment 95: number 52 in the text, 242 hops</title></rect>
<rect x="379.8" y="294" width="2.4" height="22" fill="var(--bf-vz-axis)"><title>segment 36: number 53 in the text, 471 hops</title></rect>
<rect x="383.2" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 46: number 54 in the text, 188 hops</title></rect>
<rect x="384.5" y="294" width="4.5" height="22" fill="var(--bf-vz-axis)"><title>segment 21: number 55 in the text, 756 hops</title></rect>
<rect x="390.0" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 80: number 56 in the text, 10 hops</title></rect>
<rect x="390.1" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 83: number 57 in the text, 96 hops</title></rect>
<rect x="390.8" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 25: number 58 in the text, 96 hops</title></rect>
<rect x="391.4" y="294" width="0.8" height="22" fill="var(--bf-vz-axis)"><title>segment 19: number 59 in the text, 255 hops</title></rect>
<rect x="393.3" y="294" width="17.1" height="22" fill="var(--bf-vz-axis)"><title>segment 23: number 60 in the text, 2,512 hops</title></rect>
<rect x="411.4" y="294" width="8.0" height="22" fill="var(--bf-vz-axis)"><title>segment 88: number 61 in the text, 1,244 hops</title></rect>
<rect x="420.4" y="294" width="3.5" height="22" fill="var(--bf-vz-axis)"><title>segment 26: number 62 in the text, 620 hops</title></rect>
<rect x="424.8" y="294" width="16.6" height="22" fill="var(--bf-vz-axis)"><title>segment 3: number 63 in the text, 2,443 hops</title></rect>
<rect x="442.5" y="294" width="23.3" height="22" fill="var(--bf-vz-2)"><title>segment 68: number 64 in the text, 3,372 hops</title></rect>
<text x="454.6" y="309.0" text-anchor="middle" fill="var(--bf-vz-2-ink)" font-size="11" font-weight="600" pointer-events="none">68</text>
<rect x="466.8" y="294" width="1.8" height="22" fill="var(--bf-vz-axis)"><title>segment 18: number 65 in the text, 388 hops</title></rect>
<rect x="469.6" y="294" width="7.9" height="22" fill="var(--bf-vz-axis)"><title>segment 14: number 66 in the text, 1,230 hops</title></rect>
<rect x="478.4" y="294" width="6.2" height="22" fill="var(--bf-vz-axis)"><title>segment 58: number 67 in the text, 1,000 hops</title></rect>
<rect x="485.6" y="294" width="2.6" height="22" fill="var(--bf-vz-axis)"><title>segment 17: number 68 in the text, 495 hops</title></rect>
<rect x="489.2" y="294" width="0.7" height="22" fill="var(--bf-vz-axis)"><title>segment 59: number 69 in the text, 233 hops</title></rect>
<rect x="490.9" y="294" width="0.7" height="22" fill="var(--bf-vz-axis)"><title>segment 6: number 70 in the text, 229 hops</title></rect>
<rect x="492.5" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 41: number 71 in the text, 170 hops</title></rect>
<rect x="493.8" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 56: number 72 in the text, 188 hops</title></rect>
<rect x="495.1" y="294" width="17.0" height="22" fill="var(--bf-vz-axis)"><title>segment 31: number 73 in the text, 2,490 hops</title></rect>
<rect x="513.1" y="294" width="6.0" height="22" fill="var(--bf-vz-axis)"><title>segment 38: number 74 in the text, 968 hops</title></rect>
<rect x="520.1" y="294" width="10.5" height="22" fill="var(--bf-vz-axis)"><title>segment 40: number 75 in the text, 1,593 hops</title></rect>
<rect x="531.5" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 32: number 76 in the text, 211 hops</title></rect>
<rect x="533.1" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 91: number 77 in the text, 224 hops</title></rect>
<rect x="534.7" y="294" width="0.8" height="22" fill="var(--bf-vz-axis)"><title>segment 29: number 78 in the text, 250 hops</title></rect>
<rect x="536.5" y="294" width="5.5" height="22" fill="var(--bf-vz-axis)"><title>segment 65: number 79 in the text, 895 hops</title></rect>
<rect x="542.9" y="294" width="4.6" height="22" fill="var(--bf-vz-axis)"><title>segment 2: number 80 in the text, 770 hops</title></rect>
<rect x="548.5" y="294" width="4.4" height="22" fill="var(--bf-vz-axis)"><title>segment 70: number 81 in the text, 755 hops</title></rect>
<rect x="553.9" y="294" width="12.9" height="22" fill="var(--bf-vz-axis)"><title>segment 90: number 82 in the text, 1,931 hops</title></rect>
<rect x="567.9" y="294" width="1.5" height="22" fill="var(--bf-vz-axis)"><title>segment 76: number 83 in the text, 352 hops</title></rect>
<rect x="570.4" y="294" width="10.8" height="22" fill="var(--bf-vz-axis)"><title>segment 71: number 84 in the text, 1,642 hops</title></rect>
<rect x="582.2" y="294" width="0.6" height="22" fill="var(--bf-vz-axis)"><title>segment 28: number 85 in the text, 80 hops</title></rect>
<rect x="582.8" y="294" width="5.8" height="22" fill="var(--bf-vz-axis)"><title>segment 75: number 86 in the text, 945 hops</title></rect>
<rect x="589.6" y="294" width="9.3" height="22" fill="var(--bf-vz-axis)"><title>segment 78: number 87 in the text, 1,425 hops</title></rect>
<rect x="599.9" y="294" width="12.4" height="22" fill="var(--bf-vz-axis)"><title>segment 82: number 88 in the text, 1,858 hops</title></rect>
<rect x="613.3" y="294" width="5.2" height="22" fill="var(--bf-vz-axis)"><title>segment 39: number 89 in the text, 866 hops</title></rect>
<rect x="619.5" y="294" width="20.4" height="22" fill="var(--bf-vz-axis)"><title>segment 84: number 90 in the text, 2,964 hops</title></rect>
<rect x="640.9" y="294" width="11.6" height="22" fill="var(--bf-vz-axis)"><title>segment 50: number 91 in the text, 1,750 hops</title></rect>
<rect x="653.5" y="294" width="24.8" height="22" fill="var(--bf-vz-4)"><title>segment 94: number 92 in the text, 3,577 hops</title></rect>
<text x="666.4" y="309.0" text-anchor="middle" fill="var(--bf-vz-4-ink)" font-size="11" font-weight="600" pointer-events="none">94</text>
<rect x="679.3" y="294" width="1.2" height="22" fill="var(--bf-vz-axis)"><title>segment 45: number 93 in the text, 309 hops</title></rect>
<rect x="681.5" y="294" width="7.0" height="22" fill="var(--bf-vz-axis)"><title>segment 66: number 94 in the text, 1,114 hops</title></rect>
<rect x="689.6" y="294" width="2.6" height="22" fill="var(--bf-vz-axis)"><title>segment 12: number 95 in the text, 493 hops</title></rect>
<rect x="693.1" y="294" width="13.9" height="22" fill="var(--bf-vz-axis)"><title>segment 93: number 96 in the text, 2,063 hops</title></rect>
<text x="60" y="332" class="bf-tm">first hop</text>
<text x="708" y="332" text-anchor="end" class="bf-tm">hop 89,874</text>
</svg>
<figcaption>Every bar is one segment, and the four longest are numbered in both pictures. The hop counts and the order are the block's own (<code>research/explainer-film/fixtures/block.json</code>). The lanes and rounds are replayed from the kernel's assignment rule, and are not a timing.</figcaption>
</figure>
<!-- stages:end chase-lanes-svg -->

### Recovering the order of the segments

When the last segment closes, `follower[i]` names the segment that comes after segment $i$ in the text. `trace_cycle` starts at segment 0, which begins at `root` and so opens the text, and reads the order off by following `follower` 96 times. In the example it begins 0, 79, 74, 61, 33, 30. The pages are not moved. Each segment keeps its first page, its last page and the number of codes in the last, and spelling visits the segments in the order traced.

The same step guards against a permutation that is not a single cycle, as a periodic or damaged block can produce. The stage succeeds only if the lanes recorded exactly $m$ codes and the trace passes through all 96 segments once and ends where it began. Otherwise it reports nothing, and the block goes to an older walk that handles several cycles.

### Why take turns on one thread?

A lone walk can't be hurried. The address of each load is inside the result of the one before it, so a core that could have many loads in flight has only one, and spends most of its time waiting for it. The links of the example, at 351 KiB, don't fit in the 256 KiB L2 cache of the Core i9-10900K used for the measurements below, so some of those waits reach the shared L3.

Hops in *different* segments don't depend on one another. When one thread interleaves twelve lanes, the core meets twelve independent loads in a row, and its out-of-order engine starts them all without waiting for the first. By the time the thread returns to a lane, that lane's link has arrived or is well on its way. This is **memory-level parallelism**: each load takes as long as it did, but the waits overlap. No second thread is involved, and in a parallel decode every worker does this on its own block.

Counting the hops that must happen one after another shows what there is to gain. A single walk of the example is a chain of 89,874 loads. Twelve lanes finish in 309 rounds of 32, so the longest chain is 9,888. With eight lanes it would be 426 rounds, or 13,632. These are counts of dependent hops and not times: a core also needs cycles to issue each hop, which becomes the limit once the waits are hidden.

### Twelve lanes or eight

The number of lanes is chosen block by block, from the number of bits a row index needs, which is the smallest $b$ with $m \le 2^b$:

| Row index | Kept rows | Kernel | Lanes |
|---|---|---|---:|
| 17 or 18 bits | 65,537 to 262,144 | `run_out_u16_const_bits::<17, 12>` or `::<18, 12>` | 12 |
| any other width | up to 65,536, or more than 262,144 | `run_out_u16_v2_fast` | 8 |

The 12-lane kernel has been the default since v0.5.35, and it takes 232 of the 233 Open blocks of the Wikidata corpus (99.6%). The example needs 17 bits. In v0.5.33 and v0.5.34 the 8-lane kernel chased every block that reached this stage, and a build without the Cargo feature `chase-wide-const-bits`, which `worker-kernel-stack` turns on by default, still does that. Both kernels cut the tour at the same 96 anchors and record the same codes in the same order.

What limits the number of lanes is registers. An x86-64 core has sixteen general-purpose registers, one of which is the stack pointer. A lane's state must stay in a register through the inner loop: if it spills to the stack, every hop pays an extra store and load. The 8-lane kernel takes the index width as a run-time value, so besides its eight lane states it holds the shift count (twice, because a variable `shr` takes its count in `cl`) and the mask. The 12-lane kernel is compiled once for 17 bits and once for 18, so shift and mask are constants inside the instructions. That releases three registers, and one more was unused. The compiled loop then has a use for all fifteen: twelve lane states, the address of `links`, the position in the quantum, and one scratch register. A hop is five instructions, with no spill:

```asm
movl  %ebx, %ebp              # copy the lane's link
shrl  $17, %ebp               # its code half
movw  %bp, 1192(%rsp,%r12)    # store the code in the lane's batch
andl  $131071, %ebx           # its row half
movl  (%r13,%rbx,4), %ebx     # load the next link
```

The immediate shift is also cheaper on these cores, one micro-operation where the shift by `cl` takes three. Twelve suits the memory system as well. A Skylake or Comet Lake core has twelve line fill buffers, the entries that track L1 misses in flight, so twelve lanes can keep every one of them busy and further lanes would have to queue. It also divides the 96 segments evenly.

### What spelling receives

The stage hands over the tour pages, the first and last page of each segment, and the order of the segments. [Spelling](spelling.md) reads the codes in that order and looks each one up in two small tables. In the example:

| Word | Codes | Share of hops | Bytes written | Share of bytes |
|---|---:|---:|---:|---:|
| one letter | 74,596 | 83.0% | 74,596 | 8.3% |
| 2 to 16 bytes | 8,516 | 9.5% | 48,290 | 5.4% |
| 17 bytes or more | 6,762 | 7.5% | 777,045 | 86.3% |
| **total** | **89,874** | | **899,931** | |

The first hop leaves row 35,272 with the code of an 89-byte word that begins `412157,"id":"Q5412157"},"type":"wikibase`, and arrives at row 89,397, whose own word has 60 bytes. The chase saw two codes of two bytes each.

Where the pages live depends on the call. In most routes `phase1_setup` puts them at the far end of the block's own output buffer, which spelling fills from the front. `decode_parallel` writes them to a separate buffer (`Program::record`), because a block there is spelled later, once its place in the contiguous result is known. The block's exact length after run-length expansion, which fixes that place, is found just before the chase: `interval_rle::edited_length` works it out from the return words and the bands of rows that carry them.

<aside class="il-gloss" markdown>**Why the chase grows faster than linearly in $m$.** Across the 233 Open Wikidata blocks, $m$ ranges from 65,112 to 231,600 retained rows, so the `4 B × m` links table grows from 255 KiB to 906 KiB. On Intel's Skylake and Comet Lake cores, each private L2 cache holds 256 KiB: small-$m$ blocks stay mostly L2-resident, whereas large-$m$ blocks spill into shared L3—creating a sharp negative linear-fit intercept (`−42.1%` on VM) and adding another `+15%` to the i9 per-row slope when ten threads contend for L3.</aside>

## The mathematics

Let $S$ be a well-formed `WordIET` representing $(\mathrm{LF}_L, L)$ on the retained prefix $[0, m)$ (`m = S.totalWidth`), and let $\Psi_m = S^{\mathrm{flip}}.\mathrm{eval}$ be the wired forward [first-return map](../blog/2026-12-19-costs-defined-by-the-proof.md). Starting from any retained row $p < m$, iterating $\Psi_m$ for $k$ hops collects the concatenated tour words (`tourWords`):

$$
\begin{aligned}
\mathrm{tourWords}(S, p, 0) &= \varepsilon, \\
\mathrm{tourWords}(S, p, k + 1) &= S.\mathrm{wordAt}(\Psi_m(p)) \mathbin{\Vert} \mathrm{tourWords}(S, \Psi_m(p), k).
\end{aligned}
$$

Because the original BWT starting row $\mathrm{origPtr}$ need not lie inside $[0, m)$, [`LeanBwt/Inversion.lean`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean) ([Proving what unsafe Rust takes on trust](../blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md)) defines the intrinsic starting offset and starting row whenever $\mathrm{origPtr}$'s forward orbit meets $[0, m)$:

$$
\begin{aligned}
r_0 &= \mathrm{startOffset}(\pi, m, \mathrm{origPtr}) := \min\{\, r \ge 0 : \Psi^r(\mathrm{origPtr}) < m \,\}, \\
p_0 &= \mathrm{startRow}(\pi, m, \mathrm{origPtr}) := \Psi^{r_0}(\mathrm{origPtr}).
\end{aligned}
$$

Then `startRow_spec` proves $p_0 < m$, $r_0 < |S.\mathrm{wordAt}(p_0)|$, and $\pi^{r_0}(p_0) = \mathrm{origPtr}$.

How many hops must the chase take to emit all $n$ bytes of the block? `LeanBwt/Cost.lean` defines `tourLength` as the minimum number of $\Psi_m$ steps whose accumulated words reach the remaining byte count $n - r_0$, and proves `tourLength_eq_totalWidth_of_singleCycle`: whenever the BWT permutation $\pi$ is a single $n$-cycle (which holds for every primitive block, and for 233/233 Open Wikidata blocks), the tour visits every retained row exactly once:

$$
L_{\text{tour}} = \mathrm{readoutTourLength}(S, p_0, r_0, n) = m.
$$

Multi-lane chasing partitions this single cycle of length $m$ at $A$ anchor vertices ($A = 96$ in the shipped code) $a_0, a_1, \dots, a_{A-1}$ into $A$ disjoint directed paths whose lengths sum identically to $m$. Because every lane follows the exact same deterministic edges $\Psi_m$, concatenating the recorded segments in the order in which the cycle visits their anchors produces the exact same $m$-code sequence as a single sequential chase.

## Formal statements in Lean

`LeanBwt/Inversion.lean` defines the tour walk and intrinsic starting pair, while `LeanBwt/Cost.lean` proves that `tourLength` suffices for exact readout and equals `m` identically on every single-cycle block.

<!-- stages:begin chase-lean-table -->
| Declaration | Kind | Source | Role |
|---|---|---|---|
| [`LeanBwt.tourWords`](https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.tourWords) | `def` | [Inversion.lean:34](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L34) | Iterates `S.flip.eval` (`Ψ_m`) for `k` hops from starting row `p`. |
| [`LeanBwt.startRow`](https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.startRow) | `def` | [Inversion.lean:54](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L54) | Identifies the unique retained row `p ∈ [0, m)` whose return word contains `origPtr`. |
| [`LeanBwt.startOffset`](https://lmmx.github.io/mibz2/lean/LeanBwt/Inversion.html#LeanBwt.startOffset) | `def` | [Inversion.lean:49](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L49) | Exact byte offset of `origPtr` inside `startRow`'s return word. |
| [`LeanBwt.tourLength`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.tourLength) | `def` | [Cost.lean:451](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L451) | Minimum number of `Ψ_m` tour hops required to spell all `n` bytes. |
| [`LeanBwt.tourLength_eq_totalWidth_of_singleCycle`](https://lmmx.github.io/mibz2/lean/LeanBwt/Cost.html#LeanBwt.tourLength_eq_totalWidth_of_singleCycle) | `theorem` | [Cost.lean:791](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Cost.lean#L791) | Proves `readoutTourLength = m` on every primitive (single-cycle) BWT block. |
| [`LeanBwt.CarriedFacts.visits`](https://lmmx.github.io/mibz2/lean/LeanBwt/CarriedFacts.html#LeanBwt.CarriedFacts.visits) | `def` | [CarriedFacts.lean:236](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/CarriedFacts.lean#L236) | Count half-map crossings and modeled four-way LRU misses in canonical visit order. |
| [`LeanBwt.AdditionalFacts.windows`](https://lmmx.github.io/mibz2/lean/LeanBwt/AdditionalFacts.html#LeanBwt.AdditionalFacts.windows) | `def` | [AdditionalFacts.lean:128](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/AdditionalFacts.lean#L128) | Count non-primary windows that can receive a first singleton seed during wiring. |
<!-- stages:end chase-lean-table -->

## Rust implementation

Both the single-thread/streaming route (`phase1_setup`) and the 10T direct deferred-tour route (`Program::record` → `chase_pages`) reach the chase through `chase_pages` in `src/open/out_tail_tour.rs`, so both choose between the same two kernels: `run_out_u16_const_bits` with twelve lanes when a row index takes 17 or 18 bits, and the 8-lane `run_out_u16_v2_fast` for any other width.

<!-- stages:begin chase-rust-table -->
| Function | Source | Role |
|---|---|---|
| [`Arena::run_out_u16_const_bits`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1632) | [src/open/out_tail_tour.rs:1632](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1632) | Default since v0.5.35 when a row index takes 17 or 18 bits: 12-lane interleaved pointer-chase kernel, compiled once per width, writing 32-step quanta of 16-bit word codes to tour pages. |
| [`Arena::run_out_u16_v2_fast`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1510) | [src/open/out_tail_tour.rs:1510](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1510) | Fallback for every row-index width other than 17 or 18 bits: the 8-lane kernel, with the width as a run-time argument and the same 32-step quanta and tour pages. |
| [`Arena::phase1_setup`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L964) | [src/open/out_tail_tour.rs:964](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L964) | Checks the block and calls `chase_pages` with the tour pages at the end of the output buffer. Used by every route but `decode_parallel`'s. |
| [`Arena::chase_pages`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1002) | [src/open/out_tail_tour.rs:1002](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1002) | Places the 96 anchors and their sentinels in `links`, picks the 12-lane or the 8-lane kernel, and puts the links back. |
| [`trace_cycle`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1980) | [src/open/out_tail_tour.rs:1980](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1980) | Follows `follower` from segment 0 to give the 96 segments in the order of the text, or refuses if they are not one cycle. |
| [`Program::record`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L187) | [src/open/out_tail_tour/program.rs:187](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour/program.rs#L187) | Runs `chase_pages` into a separate page buffer for `decode_parallel`, which spells the block later, straight into its place in the result. |
| [`count::cache`](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L162) | [research/composition-probes/carried-facts/count.rs:162](https://github.com/lmmx/mibz2/blob/master/research/composition-probes/carried-facts/count.rs#L162) | Research model. Replay canonical visit addresses without interleaving or prefetch. |
<!-- stages:end chase-rust-table -->

## Cost decomposition

Every measurement in this section was taken on the 8-lane kernel, `run_out_u16_v2_fast`: the hardware counters on v0.5.33, and the per-block fits on builds of the same period. For the 12-lane kernel this page has only its effect on whole decodes ([Levers tried](#levers-tried)), with no stage counters or price per row.

On that kernel, the chase is the cleanest **backend-bound** stage in the entire decoder: 55.1% Backend Bound at 1T, 56.2% at 10T streaming, and 60.2% at 10T direct, with barely 4% Bad Speculation and an IPC around 1.1–1.3. On physical i9 hardware (`distillate-i9` `m3`), `m` alone explains **$97.3\%$** of block-to-block settled-walk time at 1T (`2.69 ns/row`) and **$97.5\%$** at 10T (`3.09 ns/row`), directly measuring the `+15%` L3-contention penalty when ten workers chase concurrently.

<!-- stages:begin chase-cost-table -->
### Hardware counters on Intel Core i9-10900K

| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |
|---|---:|---:|---:|---:|---|
| 1T `decode` (default) | 759.2 M (12.6%) | 1.09 | 1.21 | 1.94 | 40.1 / 3.8 / 1.0 / 55.1% |
| 1T `decode` (`jcc32`) | 704.6 M (11.9%) | 1.11 | 1.33 | 1.90 | 40.4 / 0.5 / 1.0 / 58.1% |
| 10T stream (default) | 724.0 M (14.2%) | 1.09 | 1.27 | 1.99 | 38.6 / 4.0 / 1.2 / 56.2% |
| 10T direct (default) | 831.6 M (11.5%) | 1.11 | 1.12 | 2.01 | 34.6 / 3.5 / 1.6 / 60.2% |

### Cost-map regression fits (233 Open Wikidata blocks)

| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |
|---|---|---:|---|---|
| chase_or_walk (VM 1T direct) (184.7 µs) | `m (tour_len)` | **0.9627** | 14.8 µs (8.0%) · -42.1% | `m` 2.30 ns |
| settled_walk (i9 1T min, #m3) (358.1 µs) | `m (tour_len)` | **0.9732** | 14.6 µs (4.1%) · +14.5% | `m` 2.69 ns |
| settled_walk (i9 1T jcc32 min) (357.0 µs) | `m (tour_len)` | **0.9744** | 14.1 µs (4.0%) · +15.2% | `m` 2.65 ns |
| settled_walk (i9 10T min, #m3) (404.2 µs) | `m (tour_len)` | **0.9746** | 16.4 µs (4.0%) · +12.8% | `m` 3.09 ns |
<!-- stages:end chase-cost-table -->

### Inside the stage

<!-- stages:begin chase-substage-table -->
From the cost map (`analysis-summary.json`), physical i9 `distillate-i9` `m3` per-block settled-walk timings, and `#3718` stage counters. All were measured on the 8-lane kernel (`run_out_u16_v2_fast`), before the 12-lane kernel became the default in v0.5.35.

| Sub-stage / component | Count or share | Measured cost / mechanism |
|---|---|---|
| Working-set scaling (`4 B × m` links table vs 256 KiB L2) | m = 65,112–231,600 rows → 255–906 KiB links table (mean 445 KiB) | Superlinear in `m`: VM intercept −42.1% (`2.30 ns/row`), resid corr `chase_miss32 = −0.632` |
| Physical i9 1T vs 10T L3 contention (`distillate-i9` `m3`, `settled_walk`) | 26,567,581 tour hops across 233 Open blocks (`max |tour_len - m| = 0`) | `m` slope rises +15% from 1T (`2.69 ns/row`, R²=0.9732) to 10T (`3.09 ns/row`, R²=0.9746) |
| Branch-alignment sensitivity (`1t` default vs `jcc32` in `#3718`) | 759.2 M cyc (IPC 1.21, 55.1% BE) default vs 704.6 M cyc (IPC 1.33, 58.1% BE) `jcc32` | −7.2% cycles in `jcc32` on 1T (`chase_or_walk` is the one stage that shifts under 32B alignment) |
<!-- stages:end chase-substage-table -->

## Permutation atlas role

**Atlas role: Consumer.** The tour's chase is the direct consumer of the permutation atlas. Its entire runtime is $m$ hops times the cache-level price of a random hop at working-set size `4 B × m`. Shrinking $m$ (fewer retained rows) or moving hops from random L3 latency toward sequential L1/L2 latency (by relabelling retained rows) attacks both factors of that product directly—and also shrinks downstream [spelling](spelling.md) and [wiring](wiring.md) simultaneously.

## Levers tried

The decoupled chase is kept in both widths, the 12-lane `run_out_u16_const_bits` (shipped in v0.5.35) and its 8-lane fallback `run_out_u16_v2_fast`, as is v0.5.33's deferred interval tour (`Program::record`). The table also lists a 12-lane chase as killed, and the two results do not conflict. `wide-lane-chase` widened the 8-lane kernel as it stood, with `bits` still a run-time value: the shift count and the mask held registers that the extra lanes needed, so lane state spilled onto the stack at 12 and at 16 lanes. The kernel that shipped compiles a separate copy for each of 17 and 18 bits, which gives those registers back, and 12 lanes then run without a spill. Elsewhere, replacing the pointer chase with index-order splice contraction (`splice-contraction-step`) proved slower per row on the i9; and offline atlas consumers (`F1a`, `F4a`, `top-3gram-flat`) showed that cutting chase time in half or better is straightforward *if* the constructor can be made cheap enough—none of their constructors came within 2× of break-even.

<!-- stages:begin chase-levers-table -->
| Lever | Status | Change | Measured outcome | Record |
|---|---|---|---|---|
| Decoupled 8-lane chase into u16 code pages (`run_out_u16_v2_fast`) | **Kept** | Overlaps 8 independent cache-missing pointer loads in 32-step quanta with zero register spills. This stage's only kernel in v0.5.33 and v0.5.34, and since v0.5.35 the fallback for row indices of other than 17 or 18 bits. | On v0.5.33: 55–60% backend-bound on i9 (3.8–4.0% BadSpec); MLP hides most L3 latency. | [Four lanes forward](../blog/2026-11-28-four-lanes-forward.md) |
| 12-lane chase with a compile-time index width (`run_out_u16_const_bits`, `chase-wide-const-bits`, v0.5.35) | **Kept** | Compiles the chase separately for 17-bit and 18-bit row indices, so the shift and mask are immediates and 12 lane states fit in registers. | 0 lane spills. Alone on i9, whole-decode time ×0.956 [0.925, 0.988] at 10T (`par_fused`, Wikidata x4), but ×0.983 [0.953, 1.014] in the `jcc32` build, where the interval includes no change, so it was not adopted alone. Shipped as part of `worker-kernel-stack`, which together measured ×0.914 [0.882, 0.946]. | [i9 readback](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-overnight.md#earlier-i9-comparisons-used-to-choose-the-parent) |
| Deferred interval tour (`Program::record`, v0.5.33) | **Kept** | Finds the block's exact output size first (`interval_rle::edited_length`), then chases into a separate page buffer, so the block can be spelled straight into the contiguous destination. | −9.0% `decode_parallel` API time at 10T on i9 (160.4→145.6 ms, 5.76 GB/s). | [v0.5.33 release](https://github.com/lmmx/mibz2/releases/tag/v0.5.33) |
| 12-lane & 16-lane scalar chase with a run-time index width, and AVX2 `vpgatherdd` (`wide-lane-chase`) | **Killed** | Raised decoupled chase lanes from 8 to 12/16 (scalar and gather) to extract more MLP. `bits` stayed a run-time value, unlike in the 12-lane kernel that shipped. | Scalar spilled 24 (12L) and 42 (16L) `rsp` ops vs 0 at 8L; failed frozen spill/speed rule. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Boxed 8-lane forward walk on 4 KiB slabs (`boxed-wide-lanes-i9`) | **Killed** | Ran 8 forward lanes on boxed slabs without the flat arena on i9. | Stopped on i9: failed adoption gate across 18 Williams rounds. | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Index-order splice contraction (`splice-contraction-step`) | **Killed** | Replaced random pointer chase with sequential index-order doubly linked splice contraction. | 7.20 ns/row (6.06 with free predecessors) vs 5.10 ns/row for chase-4 on i9 (`m = 116,600`). | [frontier/dead-ends.tsv](https://github.com/lmmx/mibz2/blob/master/frontier/dead-ends.tsv) |
| Offline atlas consumers (F1a / F4a / top-3gram-flat) | **Killed** | Aggressive permutation compression cutting held-out walk time from 80 ms to 26–40 ms (21 ms on top-3gram-flat). | Constructors cost 2.2–2.6× (online) or 27–37× (offline) the entire control. | [Stage docs & atlas journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-19-stage-docs-and-paper-priced-atlas.md) |
| Change physical order or anchor placement | **Stopped** | V1–V5 test successor mailboxes, epoch colouring, local contractions, paired page literals and seeding windows from singleton writes. | Colouring adds 6,148 model misses. Only three disjoint unit translations qualify. Even at a cold L3 price the 17,561 singleton seeds save under 0.04 ms before probes. | [Handoff screen](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-20-astra-codesign.md#c16--rank-the-full-set-and-the-24-less-explored-designs) |
<!-- stages:end chase-levers-table -->

## External primitive catalogue

<!-- stages:begin chase-catalogue-table -->
Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `c7772c120512`). Full catalogue: [`primitive-catalogue.json`](https://github.com/lmmx/mibz2/blob/master/research/cost-map/results/primitive-catalogue.json).

| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |
|---|---|---|---:|---:|---:|---|
| `chase_k4` (`avx2_gather_step_k4`) | `scalar_k4` | Ainsworth & Jones 2017 (public literature) | 0.450 (1.72) | 0.451 (1.72) | 0.368× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [ref](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
| `chase_k8_gather` (`avx2_gather_step_k8_vpgather`) | `avx2_vpgatherdd_k8` | Intel AVX2 ISA (clean-room idiom) | 0.951 (3.63) | 0.952 (3.63) | 0.778× (`pbig_ref`) | [spec](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py) · [simd](https://github.com/lmmx/mibz2/blob/master/research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs) · [lean](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Primitives/Catalogue.lean) |
<!-- stages:end chase-catalogue-table -->

## Open questions

1. **Lowering $m$ cheaply on paper first (Rank 3 in [#3759](https://github.com/lmmx/mibz2/pull/3759)).** In the `#3759` cost planner, `m` (`tour_len`) drives `wiring + chase_or_walk + spell_settle` = **427.5 ms (40.4% of 10T CPU)**—with chase itself, priced on v0.5.33's 8-lane kernel, carrying `78.6 ms` 1T / `48.6 ms` 10T CPU headroom (`0.51 ns/row` 1T port-6 floor; `0.93 ns/row` 10T L3-latency floor over 6 effective LFB lanes). Any cheap 25–40% reduction in `m` whose added construction CPU stays $\le 0.35$–$0.50\times$ the `m`-side savings adds **+1.0 to +1.8 GB/s** on `10t_par_fused`, ruling out naive `LIMIT < 16` or strip-exploding fanout-1.
2. **Row relabelling to reduce L2/L3 misses.** Relabelling the $m$ retained rows so that $\Psi_m(k)$ lands closer to $k$ in memory would convert random L3 hops into sequential or L2-local hops. Pricing the relabelling pass against the `+15%` 10T L3 penalty and superlinear working-set curve will decide whether to build it.
3. **Why `jcc32` cut the 8-lane kernel's 1T chase cycles by 7.2%.** In `#3718`, measured on v0.5.33, `chase_or_walk` was the only stage where 32-byte branch alignment moved cycles appreciably at 1T (759.2 M → 704.6 M cycles, IPC 1.21 → 1.33). Pinpointing which loop branch in `run_out_u16_v2_fast` straddles a 32-byte boundary may recover that saving cleanly without a global compiler flag. The 12-lane kernel already aligns its outer loop to 64 bytes, but whether it still has a `jcc32` gap at this stage has not been counted.

---

Previous: [5. Wiring](wiring.md) · Next: [7. Spelling](spelling.md) · Back to [Decoder stages](index.md)
