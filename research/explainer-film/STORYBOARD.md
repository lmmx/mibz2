# Storyboard

> This describes the scenes as they are drawn, each on its own clock, with the times of the first, silent cut. What the film
> now shows of them, in which order and for how long, is in [`src/cut.rs`](src/cut.rs) and [`SCRIPT.md`](SCRIPT.md).

The first cut was one film of about seven minutes, silent, 1920×1080 at 30 frames a second. It has to make three things
explainable: what a first-return word is, why the induced walk is cheaper on the right blocks, and why the public
calls have different throughput curves.

The words on screen, their times and the narration are in the `CUES` of each file in `src/scenes/`. This page
says what the pictures do.

## The idea that holds it together: waiting

| chapter | what waits |
|---|---|
| B | every step of the ordinary walk waits for the one before it |
| D | whole groups of steps are joined, so most of those waits go |
| E | a few hops are left, and each writes a whole word |
| G | outside the block, each public call leaves something else waiting |

B and E are **the same picture at two sizes**: two rails and a walk, with 33 columns and one letter on each link,
then with six columns and a word on each link. D is how the first turns into the second.

## Picture language

A printed plate: paper, ink, flat colour. No gradients, shadows, icons or camera effects.

| thing | drawn as | never |
|---|---|---|
| a letter that will be written | a solid tile, white on its own hue | destroyed. Tiles move; they do not fade out |
| where a letter goes when sorted | an outlined cell on the **upper rail** | |
| the last column | tiles on the **lower rail** | |
| a row | one column of the picture, with its number above | |
| a step of the walk | a line from the upper rail down to the same letter, then straight up | drawn in any other direction |
| a long run | one ribbon in the letter's hue | |
| a kept row | gold, and a thick post or a gold floor | gold for anything else |
| what is happening now | red, and an outline, a cut or a taller mark | red for anything else |
| a word | a tower of tiles, read downwards | letters running along a slope |
| waiting | hatching, wherever something waits: a load, a worker, a caller | hatching for anything else |
| the text | one line across the top. Every row is a stop between two letters. The original walk is above it, the present one below | |

Hues belong to letters for the whole film: `a` blue, `n` sea green, `b` violet, `!` green, `,` slate, space grey, a
count dark brown. All are cool or grey, so gold and red stay free.

Type: EB Garamond for words about the data (captions 50 px), JetBrains Mono for data. Nothing that must be read is
under 28 px. One caption at a time, at most two lines, centred at the bottom.

**Words with one meaning each.** *Step*: B's walk. *Join*: D. *Hop*: E's walk. *Stop*: a place in the text line. *Kept*:
retained. *Long run*: thick strip. "First-return induction" is said once, as the name of what was just seen.

The text line is there for the viewer. Return says so: the decoder does not have it yet.

**Two blocks, never mixed.** Whenever a block's data are on screen, the corner says which: "Miniature: 33 rows", or "A real
block: 899,931 rows", and where it matters what counts as long in it. No speed, share or saving is quoted from the miniature.

## Fixed places

| | y | |
|---|---|---|
| chapter name, tag | 60 | left, first four seconds; right, while a block's data is shown |
| text line | 156 | 52 px a letter from x = 102 |
| upper rail | 350 | cells 46 high, row numbers above |
| lower rail | 866 | towers stand on it |
| captions | 964 | 928 and 988 for two lines |
| source of a figure | 1050 | machine, version, corpus |

Margins are 92 px. `Rails::plain`, `docked` and `spread` in `src/kit/rails.rs` are the three layouts of the columns.

## Scenes

Each scene starts on exactly the last picture of the one before. The shared ones are methods of `Stage`. These lengths are
the first cut's. The present film has seventeen chapters, and each is cut to its own recording.

| starts | scene | chapter | ends on |
|---|---|---|---|
| 0:00.0 | Opening, 9 s | Two ways through a text | `typed`: 34 letters at the top |
| 0:09.0 | Arrange, 27 s | How bzip2 arranges a text | `packed`: 66 bits at the top |
| 0:36.0 | Unpack, 29 s | | `column` |
| 1:05.0 | Walk, 35.5 s | The ordinary way back | `walked` |
| 1:40.5 | Wait, 21 s | | `walked` |
| 2:01.5 | Ribbons, 26 s | Rows that travel together | `ribbons` |
| 2:27.5 | Return, 17 s | First return | `ready` |
| 2:44.5 | Joins, 65.5 s | | `six` |
| 3:50.0 | Expand, 20 s | | `six` |
| 4:10.0 | Loop, 10 s | | `six` |
| 4:20.0 | Tape, 26.4 s | | `six` |
| 4:46.4 | Tour, 22 s | Six hops | `line_kept`: the text line alone |
| 5:08.4 | Settle, 24 s | | `both`: the text between its two walks |
| 5:32.4 | Work, 30 s | Where the work goes | `one_block`: a small square |
| 6:02.4 | Lanes, 44.2 s | Three ways to call it | `calls`: three names |
| 6:46.6 | Guide, 16 s | | an empty page |
| 7:02.6 | Close, 7 s | | `both` |
| 7:09.6 | | | 12,888 frames |

### Opening
The first frame is a title card: the film's name, a line under it, and the 34 letters of
`a banana, a banana, a banana!!!!!!` across the middle. A dot runs over the text: 33 small arcs, the last one covering
the two exclamation marks its count stands for. Then six arcs below, one after another, with the kept stops rising as
posts. Arcs and title leave, and the line of letters moves up to its place.

### Arrange
1. The last two of six `!` close up into a `+2`: 34 letters, 33 bytes.
2. The block shrinks into the first row of a 33-row plate. The next rotation is written under it, its first letter
   gone round to the end; then the rest, quickly. The plate is texture, not reading matter.
3. The rows sort themselves. The text's own row, outlined, sinks from 0 to 14.
4. Rows 27 to 32: all begin with `n`, all end in `a`. A row's last letter stands just before its first in the text.
5. The other columns leave. The last column turns through a right angle onto the lower rail, top row first.
6. The column's runs are squeezed into the 66 bits, drawn to scale. With its tables the file is 52 bytes.

### Unpack
Three parts: the bits across the top, the code table and the front list in the middle, the column on the lower rail.
The current code is outlined, looked up, and does one thing: pick a letter from the list, which moves to the front and is
written; or write the front letter again. Two codes slowly, then `A` and `B`, then the rest quickly.
Then 30 real codes across symbol 50 of the real block: the table changes, and "once more" is `00` before and `000`
after. Back to the finished column.

### Walk
1. A copy of the column rises and sorts itself onto the upper rail, equal letters in order. Each letter's path stays as
   its line.
2. Rows 21 to 23 end in `b`. Three strips show their text; the `b` goes from the end to the front of each, and they are
   rows 24 to 26, still in order. That is why the lines are right.
3. From row 14: down the line, write the letter; straight up; down the next. Three steps slowly, then a second's pause.
4. The other 30 steps, the text line growing with each.

### Wait
1. The upper cells turn into numbers and come down onto the tiles: each column is one word of memory, the next row and
   the row's own letter, `(next row << 8) | letter` in both C decoders. Row 14 gives only a number; row 5 gives `a`
   and the next number.
2. The real block's table, 3.6 MB, as one bar with the walk's genuine first landings. Under it, a time line: each load is a
   hatched bar that starts where the last one ended.
3. bzip2: the same chain with run expansion and checksum work inside the wait. The parallel lbzip2: such a chain on every
   thread, each with a block of its own.
4. Back to the miniature, where every row is visited once.

### Ribbons
1. The six lines of `n` stay lit, the rest dims; rows 27 to 32 land on 15 to 20, twelve places to the left.
2. They close up into one ribbon. The other long runs follow. The rows of short runs, and row 14, turn gold. The text line
   gets its posts.
3. The picture pulls back to the real block: 3,448 ribbons, drawn to scale. Two bars: runs, rows.
4. Forward again to the miniature.

### Return
An arc over `a banana,` from the post of row 14 to that of row 2. Then the dock opens at the left, and the kept rows' letters
move into it. The walker does not appear again until Tour: the words are not found by walking.

### Joins
Each join: outline the last rows; lift the block; set it down where the ribbon above those rows lands; the empty columns
leave. The stops close on the text line in the same frames.

| join | new idea | seconds |
|---|---|---|
| 1 | the move, traced once for one column and then for six | 12 |
| 2 | the same again, no words | 5 |
| 3 | a ribbon wider than the block: it is slit. The text gives the reason | 14 |
| 4 | equal widths | 5 |
| 5, 6 | faster; a block that is only a start | 6 |
| 7 | a block wider than the ribbon | 7 |
| 8 to 11 | one row at a time, one second each | 4 |
| 12 to 14 | the last three | 4 |
| | the six columns spread out, and nothing moves | 6 |

Three counters: joins, steps left, bytes (always 33).

### Expand
The tower of row 14 lies down along the text. The stops inside it open again in the reverse order of the joins. The
original walk is retraced above it: rows 14, 5, 26, 23, 32, 20, 29, 17, 11, 2. The other words follow into their places.
The method gets its name, and the source line cites the Lean model.

### Loop
The page moves aside to another small text, `bananabananabanana`: one kept row, nine joins, the last one a ribbon of two
rows that lands where it starts. Nobody enters it; it falls. One word is left, `banana`, written three times. The page moves
back.

### Tape
1. The tape: 256 single letters, then the ten copies the joins made, 67 letters, each laid down from two earlier places.
2. A word is a start and a length. Six kept rows need four entries, because neighbours with the same word share one.
3. The real block: 899,931 rows fall in 11,215 joins, at an even pace, with both counts running. The joins as a bar beside
   the rows, to scale.
4. The gate: how many runs a block has for its rows decides whether it gets a map or the ordinary walk.

### Tour
The towers slide under the rows they arrive at: equal letters in order, now six of them. B's picture is back, with a word on
every line. The walker returns and makes six hops; each word is copied to the text line. Then the real tour: its text as lines on
a page, 96 parts of genuine length, twelve walkers filling them in turns on one thread.

### Settle
1. The six words become bytes. A copy writes sixteen; the spare ones, dashed, are covered by the next word.
2. `!!!!` ends one word and its count is the next: across the seam the `+2` turns into two more `!`. 33 bytes, 34 letters.
3. The checksum runs over the finished text and meets the stored one.
4. Both walks once more over the same letters: 33 steps that wait; 14 joins and six hops.

### Work
The real block to scale. Rows kept, and the table that shrinks with them; hops and bytes in the same three kinds; one word of
320 letters and the 161 places it is written to; one bar of one thread's cycles, with its version (v0.5.33). The block
shrinks to a square: one job among many.

### Lanes
The three names stay across the top, the present one in full ink.
1. What each call is given and gives back: blocks arriving, all blocks at once; small buffers in order, one long result.
2. The stream's lanes, to scale: reading a block's codes takes 1, working on it 5.5. Few workers: the reader is far ahead. More:
   gaps open, hatched, and in the same second the curve beside them goes flat under its ceiling.
3. In memory: the reader's lane goes, every lane is full, the second curve climbs on.
4. New memory against buffers that go round.
5. ×1, ×4, ×8 as lengths, with the mark at 1 GiB of result. Then `decode_parallel` over ×8 in 0.5.35, which starts again at the
   mark, and in 0.5.36, which does not.

### Added for the third cut
The third cut shows the way back before it shows the shortcut, so it needs more pictures of the ordinary walk.

- **Front**: codes become places in the list of letters or counts, the used letter goes to the front, and the last column fills.
- **Square**: all 33 sorted rotations. A row, its first letter moved to the back, and the row that makes. Then only the two
  outer columns stay, which is what a decoder has.
- **Shuffle**: the letters of the text move into the stored order, and back.
- **Groups**: equal letters side by side in the last column stay side by side; the twelve a's need three ribbons.
- **Blocks**: a large file is cut into blocks; the small text is a block of its own.

### Added for the fourth cut
The middle was too fast, and nothing said what a kept row was kept *in*. It is now told through the list that a decoder has in
memory, and the small text is finished before the real block comes on.

- **Bundle**: the lines of six n's close up into one ribbon, then the other letters'. Runs of one or two stay thin lines.
  With Groups it takes the place of Ribbons.
- **Shorter**: the list with an entry for each row. One entry that writes nine letters makes eight others needless, and the list
  gets shorter. The rows with an entry are the kept ones. Rows 2 and 5 then show which rows those are: row 5 lies in ribbons, row
  2 does not.
- **Words**: from row 14 the walk writes nine letters before it meets a gold row again. That is a first-return word, and it goes
  into the entry. The next one is a single space.
- **Joins**, for longer: one path through both ribbons, then six, then the third join, where three rows meet a ribbon of six.
- **Large**: the real block. Its ribbons to scale, which rows are kept, why a ribbon takes 17 there, and one row in ten.
- **Gain**: how much faster the release that brought the method was than the one before it.

### Guide
The three names move into a table that builds row by row: what you have, the call, the memory, when the first bytes come, what
limits it. Then one thread, pushing data in, the names in Python, and on which machines the second and third call search.

### Close
The text line once more with both its walks, the sentence to remember, the version shown.

## What must not be said

- The old walk cannot be run in several places at once. (mibz2's own fallback does it. The contrast is fewer steps that wait.)
- The words are found by walking. The kept rows are a smaller BWT. Most words are long. Building the map is free.
- Lean verifies the shipped decoder. (It proves the step, the map and the tour of the model.)
- 0.5.36 made streaming faster. ×4 is a thread count. A stage share belongs to 0.5.36 (they are 0.5.33's).
