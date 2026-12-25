# The film on YouTube

The film is at <https://youtu.be/0XoUkFxZjSo>. This is what is entered there. The chapter times are those of `SCRIPT.md`; if the film is cut again, take them
from the chapter list that `tools/page.py` writes.

| field | value |
|---|---|
| Video | `film.mp4`, from `tools/deliver.py` (20:47, 1920 × 1080; not in git) |
| Title | How bzip2 decompression works, and how mibz2 speeds it up |
| Thumbnail | `thumbnail/youtube-thumbnail-yellow.png` |
| Subtitles | `narration.srt`, English |
| Language | English |
| Category | Science & Technology |

## Description

```text
How bzip2's Burrows-Wheeler transform works, and how mibz2 undoes it with far fewer trips to memory. Worked through on one small text, then on a real block from Wikidata. No knowledge of bzip2 needed.

mibz2 is a bzip2 decoder for Rust and Python: https://github.com/lmmx/mibz2
The film in words, with pictures: https://lmmx.github.io/mibz2/concepts/film/

Chapters
0:00 The promise
0:54 Sorting the rotations
2:27 Packing the last column
3:41 What comes next?
4:58 Finding the right letter
6:33 Why it’s slow
7:28 Rows that travel together
8:30 Which rows do we keep?
10:07 The first return
11:22 Joining two ribbons
12:55 What goes in each entry?
14:06 Six hops
14:53 A block from Wikidata
16:26 Where does the time go?
17:45 Three ways to call it
19:26 Choosing a call
20:18 Fewer steps

Made from recorded runs of mibz2 0.5.36. Speeds are for Wikidata JSON on an Intel Core i9-10900K; the time breakdown is from 0.5.33.

#bzip2 #compression #rustlang
```

## Tags

```text
bzip2, mibz2, bzip2 decompression, bzip2 explained, Burrows-Wheeler transform, inverse Burrows-Wheeler transform, BWT, data compression, lossless compression, compression algorithms, decompression, move-to-front, Huffman coding, lbzip2, Rust, Rust programming, performance optimization, cache misses, memory latency, parallel decompression, algorithms, algorithm visualization, computer science
```
