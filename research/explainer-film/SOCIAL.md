# The film on Bluesky and Twitter

The thread as it went out in December 2026: 18 posts, the first with the link to the film and then one for each of its 17
chapters, each with that chapter's video from `tools/deliver.py`. The text here is Bluesky's. Twitter's is the same thread, and
a few of its posts may be worded a little differently. The alt text is the description given with each video.

## The film

```text
🍌 How bzip2 decompression works & how mibz2 speeds it up https://youtu.be/0XoUkFxZjSo

📖 Transcript https://lmmx.github.io/mibz2/concepts/film/

A visual explainer on the fast decompression library I’ve been working on lately, which inverts the Burrows-Wheeler transform using first-return induction 🧵
```

## 1. The promise

```text
mibz2 decompresses bzip2 files, which use the Burrows-Wheeler Transform to compress the source data, hence we need to invert it to get the data back out.

You can consider the data as having been shuffled many times, and when undoing those rearrangements we want to find shortcuts
```

Alt text:

```text
Titled “How mibz2 undoes bzip2”. The letters of “a banana, a banana, a banana!!!!!!” scatter into a jumbled order with matching letters side by side, then return to their places. A dot crosses the text one letter at a time, taking 33 steps. It then crosses again in just 6 hops, most of them covering a whole “a banana” at once.
```

## 2. Sorting the rotations

```text
bzip2 splits files into blocks it compresses separately

Illustrated here with a tiny block for the phrase “a banana, a banana, a banana!!!!!!” so all its rotations fit on screen

✍️ For background on the BWT L(ast)/F(irst) data structures shown here, see: https://lmmx.github.io/mibz2/blog/2026-11-02-revisiting-space-time-tradeoff-bwt-inversion/#1-from-sorted-rotations-to-the-transformation-vector
```

Alt text:

```text
A large file is split into blocks. One tiny block holds “a banana, a banana, a banana!!!!!!”, whose last two exclamation marks are replaced with a count, “+2”. Every rotation of the text is stacked up and sorted into a 33 by 33 table, with the original text at row 14. The rows that begin with “n” all end in “a”, because “a” comes just before “n” in the text. Everything then disappears except the last column and the number 14.
```

## 3. Packing the last column

```text
The BWT tends to bring identical chars together in the last column. We exploit this by encoding chars in order we last saw them, the “Move-To-Front” list.

Consecutive repeats of any character are encoded as zeroes, which we can then run-length encode.

✍️ https://lmmx.github.io/mibz2/stages/mtf-and-runs/
```

Alt text:

```text
A row of stored numbers sits above a “move-to-front list” of the 7 different characters in the text. Each number either gives a place in the list or says how many more times to repeat the last character. The number 2 picks out “!”, which is written down and moves to the front of the list. The number 3 then picks out the comma, which does the same. This continues until the BWT’s whole last column has been written out.
```

## 4. What comes next?

```text
We’ve now recovered the last column of the BWT: sorting a copy of it will give us the first!

Since each row is a rotation of our block text, its last char immediately precedes its first (it wraps around). Matching up the two columns lets us ‘walk’ the text in its original order
```

Alt text:

```text
The sorted table of rotations is shown faintly, with row 14, the original text, highlighted. Its first letter, “a”, moves round to the end, which gives row 5. Row 5 starts with a space, so a space is the next character of the text. The table then disappears, leaving only its first and last columns. Our “a” is marked in the first column, and 12 are marked in the last, with the question “which one is ours?”
```

## 5. Finding the right letter

```text
How do we match up the two columns of the BWT when the same character occurs multiple times?

Moving the final ‘a’ to the front of all rows ending in ‘a’ preserves their relative alphabetical order

Hence the 3rd row ending in ‘a’ maps to the 3rd starting with ‘a’ (LF mapping)
```

Alt text:

```text
In the sorted table, the rows starting with “a” are numbered 1 to 12, and so are the rows ending with “a”. The 3rd in the first column, at row 14, matches the 3rd in the last column, at row 5. The same method matches the 5th space, giving the next letter, “b”. The two columns then turn on their sides, with curved lines joining each character to its match. A dot follows the lines, spelling out the text one step at a time.
```

## 6. Why it’s slow

```text
Walking the text like this is “pointer chasing”: each lookup tells you where the next one is, so the CPU can’t get a head start on it

A block can have 900,000 rows, too many to fit in its fastest cache (usually!), so it’s often stuck waiting on memory

✍️ https://lmmx.github.io/mibz2/concepts/couriers/
```

Alt text:

```text
Lines join the letters of “a banana, a banana, a banana!!!!!!” in sorted order to the same letters in the BWT’s last column. The lines then collapse into a table with one entry per row, each holding a letter and the number of the next row to visit. Entry 5 is highlighted: it holds the letter “a” and points to row 26.

It then switches to a real block, whose table has 899,931 rows and takes up 3.6 MB. Lookups land at scattered places along the table, and each one adds a separate wait of about 60 clock cycles to a timeline below. The waits run end to end and never overlap.
```

## 7. Rows that travel together

```text
Within a run of identical characters in the last column of the BWT, the LF mapping is just a constant offset.

So rather than chase a pointer for every row, we can treat long runs as single units (LF strips) and compute shortcuts for all their rows at once.

✍️ https://lmmx.github.io/mibz2/stages/pass-1/
```

Alt text:

```text
Curved lines join the BWT’s first column, along the top, to its last column, along the bottom. The six lines for the letter “n” run side by side, and merge into one wide ribbon. The 12 lines for “a” split into three ribbons, of 3, 3 and 6. Every run of 3 or more becomes a ribbon, leaving six thin lines that are too few to group.
```

## 8. Which rows do we keep?

```text
To cut down on pointer chasing, we want a smaller lookup table

Only 5% of runs in Wikidata are “thick” (17+ identical chars), but make up 87% of the rows. We compute shortcuts through the thick runs, and only keep table entries for rows in “thin” ones

✍️ https://lmmx.github.io/mibz2/stages/pass-1/
```

Alt text:

```text
A table lists the next row to visit for each of 33 rows. A single new entry for row 14 replaces nine steps: write “a banana,” then go to row 2. The ribbon diagram returns, comparing a run of three “a”s, which forms a ribbon, with a run of only two commas, which doesn’t. The six rows outside the ribbons turn gold: 0, 1, 2, 12, 13 and 14. Gold markers show where they fall in the text.
```

## 9. The first return

```text
Borrowing from symbolic dynamics, we call the bytes written between successive visits to retained BWT rows a first-return word

mibz2 can pack its dictionary code and the next row’s index into 32 bits so more entries fit in cache

✍️ See blog: Open Returns https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/
```

Alt text:

```text
Starting from gold row 14, a dot follows the lines through the ribbons, writing “a banana,” before it reaches another gold row, row 2. A caption reads “A first-return word: the text from one gold row to the next.” This becomes a table entry: row 14, go to row 2, write “a banana,”. A second entry is much shorter: from row 2, go to row 13 and write a single space.
```

## 10. Joining two ribbons

```text
We join LF strips by adding their offsets and concatenating their words. This is a discrete variant of Rauzy–Veech induction. The idea is to repeatedly shrink the LF map, replacing ‘excursions’ outside the smaller map with a single hop back in

✍️ Blog on R-V induction: https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

Alt text:

```text
A ribbon of six “a”s and a ribbon of six “n”s meet at the same six rows. A red line traces one path through both, then all six are traced together. The two ribbons merge into one that writes “an”, with the caption “One join gives six shortcuts.” Two more joins follow, one of which splits a wide ribbon into 6 paths and 3 paths. A counter falls from 33 steps to 21, with all 33 bytes still there.
```

## 11. What goes in each entry?

```text
As we eliminate rows, the first-return words grow longer.

Here we unpack one of them (“a banana,”) to reveal the 9 steps it replaces.

We’ve proved in Lean that each shortcut in our model preserves both the output and destination.

✍️ The induction stage: https://lmmx.github.io/mibz2/stages/induction/
```

Alt text:

```text
The joins continue, and the ribbons shrink away as the letters they write pile up into columns. After 14 joins, 6 steps are left and all 33 bytes are still there. Each of the six gold rows now has its own column of text: three hold “a banana” with its punctuation, two hold a single space, and one holds the count, “+2”. Captions read “This method is called first-return induction” and “Joining changes neither what the walk writes nor where it goes”, with a note that this is proved in Lean for a model.
```

## 12. Six hops

```text
Ultimately, we’re still pointer chasing, but we can now read “a banana,” in a single hop rather than chasing 9 pointers.

6 hops recover all 33 bytes of our block, leaving us to undo the initial run-length encoding to get our original text back.

✍️ https://lmmx.github.io/mibz2/stages/chase/
```

Alt text:

```text
Six columns of text are rearranged so that each stands under the row it leads to. A dot follows the lines between them, writing the whole text in 6 hops. The final count, “+2”, turns back into two exclamation marks, making six, so the 33 bytes of the block become the 34 letters of the original text. A comparison then shows 33 steps, one after another, against 14 joins followed by 6 hops.
```

## 13. A block from Wikidata

```text
On this Wikidata block, 7% of BWT runs cover 90% of rows (~900K steps → ~90K hops)

We mark 96 retained rows as anchors and interleave 12 walks on one thread to overlap memory reads. Each walk records which anchor it hits so we can reassemble the text

✍️ https://lmmx.github.io/mibz2/blog/2026-11-02-memory-level-parallelism/
```

Alt text:

```text
The ribbon diagram for a real block of 899,931 rows is a dense tangle of hundreds of ribbons. A bar shows the few rows that keep their own entries in gold, captioned “nine rows in ten belong to ribbons”. Here a ribbon needs 17 or more rows, not 3. Bars compare the ordinary walk of 899,931 steps with 11,215 joins and 89,874 hops. The walk is then split into 96 parts, and one thread switches between 12 of them, so that while one waits for memory the others carry on.
```

## 14. Where does the time go?

```text
10x fewer hops isn’t 10x faster. 29% of CPU cycles can go on their setup + 26% on the walk

In 6 Wikidata blocks, random IDs made up 5% of the text but 62% of 1-row runs. With short runs, as in prose, we interleave 32 walks over the full table instead.

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
```

Alt text:

```text
A bar divides up one thread’s time: 21% unpacking, 29% preparing and joining, 26% hopping and writing, 20% expanding and checking, and a small remainder. A bar chart shows how much faster mibz2 became with the shorter walk on a whole Wikidata file: 11% on 8 threads, 7% on 10, 8% on 12, 7% on 16 and 9% on 20. A scale then shows which blocks get joined, based on how many runs they have per 100 rows. This block, at 6.3, is in the range that does. The banana text, at 33.3, is well outside it.
```

## 15. Three ways to call it

```text
Each bzip2 block starts with a 48-bit marker (0x314159265359, from π) but has no length field

When streaming, one thread reads Huffman codes to find each block’s end (~5.7 GB/s on Wikidata). In memory, all 10 cores can search for π at once (~7.8 GB/s)

✍️ https://lmmx.github.io/mibz2/blog/2026-12-17-in-memory-reader-one-block-at-a-time/
```

Alt text:

```text
Comparing three functions: BzReader::parallel, BzReader::parallel_in_memory and decode_parallel. With the first, one thread reads the blocks in order and hands them to workers. A chart of speed against threads shows it levelling off just below 6 GB/s from 8 threads. With the second, the whole file is in memory, so ten threads can each find and decode blocks at the same time. Its line climbs higher, to almost 8 GB/s at 10 threads.
```

## 16. Choosing a call

```text
Wikidata’s 105 GB .bz2 dump expands to 1.8 TB of JSON, one entity per line, streamable with BzReader::parallel

If the .bz2 fits in RAM, use BzReader::parallel_in_memory. If you need the whole output in RAM too, use decode_parallel

✍️ Docs on mibz2 APIs: https://lmmx.github.io/mibz2/getting-started/which-api/
```

Alt text:

```text
Two of the functions reuse a few small buffers, shown going round a loop. The third, decode_parallel, fills one large result, at about 6 GB/s with nothing available until the end. A table then sums up which to use. For a pipe, socket or file: BzReader::parallel. For a whole .bz2 in memory: BzReader::parallel_in_memory. For a whole .bz2 with room for the full result: decode_parallel. In Python, mibz2.open is the first and mibz2.decompress is the third.
```

## 17. Fewer steps

```text
mibz2 (“multi-chain inversion of bzip2”) began as a way to overlap waits on memory, then induction let us avoid many of them

We skip the steps we can & overlap waits for any we can’t 🍌

…& FIN! 🎬 Thanks for watching! 🤗

🐍 uv add mibz2
🦀 cargo add mibz2

📁 lmmx/mibz2 on GitHub: https://github.com/lmmx/mibz2
```

Alt text:

```text
Recapping the method. A dot takes nine steps through the ribbon diagram to write “a banana,”. The same nine characters then become a single table entry. Two ribbons meet, and six paths through them are joined at once. Finally, the full text “a banana, a banana, a banana!!!!!!” is shown with 33 small steps above it and 6 long hops below.
```
