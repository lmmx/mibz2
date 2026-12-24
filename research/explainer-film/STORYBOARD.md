# Storyboard

One film of about seven minutes, silent, 1920×1080 at 30 frames a second. It has to make three things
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
| the text | one line across the top. Every row is a stop between two letters. The original walk is above it, the present one below | |

Hues belong to letters for the whole film: `a` blue, `n` sea green, `b` violet, `!` green, `,` slate, space grey, a
count dark brown. All are cool or grey, so gold and red stay free.

Type: EB Garamond for words about the data (captions 50 px), JetBrains Mono for data. Nothing that must be read is
under 28 px. One caption at a time, at most two lines, centred at the bottom.

**Words with one meaning each.** *Step*: B's walk. *Join*: D. *Hop*: E's walk. *Stop*: a place in the text line. *Kept*:
retained. *Long run*: thick strip. "First-return induction" is said once, as the name of what was just seen.

**Two blocks, never mixed.** The corner always says which: "Miniature: 33 rows. A long run is 3 or more", or "A real
block: 899,931 rows. A long run is 17 or more". No speed, share or saving is quoted from the miniature.

## Fixed places

| | y | |
|---|---|---|
| chapter name, tag | 60 | left, first four seconds; right, while a block's data is shown |
| text line | 156 | 52 px a letter from x = 102 |
| upper rail | 350 | cells 46 high, row numbers above |
| lower rail | 866 | towers stand on it |
| captions | 964 | 934 and 994 for two lines |
| source of a figure | 1046 | machine, version, corpus |

Margins are 92 px. `Rails::plain`, `docked` and `spread` in `src/kit/rails.rs` are the three layouts of the columns.

## Scenes

Each scene starts on exactly the last picture of the one before. The shared ones are methods of `Stage`.

| time | scene | chapter | ends on |
|---|---|---|---|
| 0:00 | Opening, 9 s | First return | `line_plain`, moved to the top |
| 0:09 | Arrange, 26 s | How bzip2 arranges a text | the column on the lower rail, packed into 66 bits |
| 0:35 | Unpack, 28 s | | `column` |
| 1:03 | Walk, 33 s | The ordinary way back | `walked` |
| 1:36 | Wait, 21 s | | `walked` |
| 1:57 | Ribbons, 25 s | Rows that travel together | `ribbons` |
| 2:22 | Return, 13 s | First return | `ready` |
| 2:35 | Joins, 64 s | | `six` |
| 3:39 | Expand, 21 s | | `six` |
| 4:00 | Tape, 21 s | | `six` |
| 4:21 | Loop, 14 s | | `six` |
| 4:35 | Tour, 22 s | Six hops | the text line, whole |
| 4:57 | Settle, 24 s | | the finished text |
| 5:21 | Work, 30 s | Where the work goes | the real block as one small tile |
| 5:51 | Lanes, 38 s | Three ways to call it | |
| 6:29 | Guide, 22 s | | |
| 6:51 | Close, 6 s | | |

### Opening
The 34 letters of `a banana, a banana, a banana!!!!!!` across the middle, the film's title above. A dot runs over the
text: 33 small arcs, the last covering the two exclamation marks its count stands for. Then six arcs below, one
after another. The line moves up to its place at the top.

### Arrange
1. The six `!` become four and a `+2` tile: 33 bytes.
2. The block becomes the first row of a 33-row plate; the other rotations are written under it, as texture. The rows sort
   themselves. The text's own row lands at 14 and is marked.
3. Rows 27 to 32 light up: all begin with `n`, all end in `a`. The last column stands out.
4. The other columns leave. The last column turns through a right angle onto the lower rail, top row first.
5. The column's runs shrink into the 66 bits, drawn to scale. A note says that with its tables the file is 52 bytes.

### Unpack
The 66 bits run across the top at 26 px a bit. The current code is outlined, looked up in the code table, and does one
thing: move a letter to the front of the list and write it, or write the front letter again. The first five codes slowly, the
rest faster. The column fills on the lower rail, in its final place.
Then 30 real codes across symbol 50 of the real block: the selector changes, and "once more" is `00` before and `000`
after. Back to the finished column.

### Walk
1. A copy of the column rises and sorts itself onto the upper rail. Each letter's path stays as its line.
2. Rows 21 to 23 end in `b`; rows 24 to 26 begin with it. Three strips show the rows' own text, and the `b` moves from
   the end to the front of each. The order does not change.
3. From row 14: down the line, write the letter, straight up. Three steps slowly, with a full second's pause after the third.
4. The rest of the 33 steps, the text line growing with each.

### Wait
1. One line becomes one word of memory: `5 | a` for row 14's step, as `(next row << 8) | letter` in both C decoders.
2. The real block's walk over its 3.6 MB table: the genuine first landings. Under it a time line: each load is a bar
   that starts where the last one ended.
3. lbzip2: the same chain with run expansion and checksum work inside the wait, and four such chains side by side.
4. Back to the miniature, every row visited.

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

Three counters: joins, stops left, letters (always 33).

### Expand
The tower of row 14 lies down along the text. The stops inside it open again in the reverse order of the joins. The
original walk is retraced above it: rows 14, 5, 26, 23, 32, 20, 29, 17, 11, 2. The other words follow into their places.
The source line cites the Lean theorem `step_eval_wordAt`.

### Tape
The ten copies the joins made, as they lie on the tape: 67 letters after the 256 single ones. A word is a start and a
length. The four bands of the dock. Then the real block's 11,215 joins at an even pace, with counts of joins and rows left.

### Loop
`bananabananabanana`: one kept row, nine joins, the last one a ribbon that ends where it begins. Then the gate: how
often the letter changes decides whether a block is induced or walked.

### Tour
The arrivals slide under their own rows: equal letters in order, six of them. The walker returns and makes six hops; each word
flies to the text line. Then the real tour: 96 parts, twelve walkers, their genuine lengths.

### Settle
Sixteen-byte copies, the spare bytes hatched, each covered by the next word. The `+2` turns into two more `!`. The
checksum. Then both walks once more, side by side, over the same line of text.

### Work
The real block to scale. Rows kept; hops and bytes in the same three kinds; one word of 320 letters and the 161 places it
is written to; one bar of one thread's cycles, with its version (v0.5.33).

### Lanes
Lanes of time, to scale: scanning a block takes 1, working on it 5.5. Each curve is drawn beside its lanes, point by
point. Then new memory against reused buffers, the three sizes, and `decode_parallel` before and after 0.5.36.

### Guide
A table that builds row by row: what you have, the call, memory at ten threads, when the first bytes come, what limits it.

### Close
The text line once more, six arcs, the sentence to remember, the version shown.

## What must not be said

- The old walk cannot be run in several places at once. (mibz2's own fallback does it. The contrast is fewer steps that wait.)
- The words are found by walking. The kept rows are a smaller BWT. Most words are long. Building the map is free.
- Lean verifies the shipped decoder. (It proves the step, the map and the tour of the model.)
- 0.5.36 made streaming faster. ×4 is a thread count. A stage share belongs to v0.5.36.
