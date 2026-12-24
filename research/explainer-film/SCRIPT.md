# Narration script

The film is silent, 7:09.60 long: 12888 frames at 30 a second. This is what a narrator would say, with the caption that is on
screen at the same time. A line starts at its time and has its room, in seconds, until the next one starts. Times are
minutes, seconds and hundredths, each the time of a frame, and frames count from 0.

[`narration.srt`](narration.srt) has the same lines and times for a program to read. Both are written by the film
itself, `cargo run --release --bin words script` and `words srt`, and a test compares them with it.

## 1. Two ways through a text (0:00.00 to 0:09.00)

### Opening: 0:00.00 to 0:09.00, frames 0 to 269

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 0:00.50 | 15 | 4.10 | Undoing bzip2's sort means walking the text, step by step. | An ordinary decoder walks this text in 33 steps. |
| 0:04.60 | 138 | 4.90 | mibz2's method joins steps first, then makes the journey in six hops. | mibz2's method joins steps first, then makes six hops. |

## 2. How bzip2 arranges a text (0:09.00 to 1:05.00)

### Arrange: 0:09.00 to 0:36.00, frames 270 to 1079

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 0:09.50 | 285 | 4.80 | First, bzip2 shortens repeats: six exclamation marks become four, and a count. | First, long repeats: four equal letters, then a count. |
| 0:14.30 | 429 | 7.00 | Then it sorts every rotation of the text like words in a dictionary, without writing them out. | Take every rotation, and sort them. |
| 0:21.30 | 639 | 5.10 | These six begin with n, and all end in a, the letter before. | Rows that begin alike often end in the same letter. |
| 0:26.40 | 792 | 4.60 | It stores only the last column, and the text's own row: fourteen. | Store only the last column, and the number 14. |
| 0:31.00 | 930 | 5.50 | Runs of equal letters are cheap: sixty-six bits. The fourteen goes into the header. | Runs of equal letters pack into 66 bits. |

### Unpack: 0:36.00 to 1:05.00, frames 1080 to 1949

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 0:36.50 | 1095 | 4.50 | Decoding begins with those bits. A table says where each code ends. | To decode, read one code at a time. |
| 0:41.00 | 1230 | 5.97 | Most codes name places in a list. The letter is written, and moves to the front. | A code picks a letter from the list. The letter moves to the front. |
| 0:46.97 | 1409 | 4.63 | A and B are digits: they count repeats of the front letter. | Codes A and B count repeats of the front letter. |
| 0:51.60 | 1548 | 3.70 | The second digit counts double: this B means four. |  |
| 0:55.30 | 1659 | 5.20 | A real block has several code tables, and may change every fifty codes. | In a real block, the code table can change every 50 codes. |
| 1:00.50 | 1815 | 5.00 | And here is the last column again. It is not the text yet. | This is the last column again, not yet the text. |

## 3. The ordinary way back (1:05.00 to 2:01.50)

### Walk: 1:05.00 to 1:40.50, frames 1950 to 3014

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 1:05.50 | 1965 | 5.50 | Sorting this column gives every row's first letter. Equal letters keep their order. | Sort these letters. Equal letters keep their order. |
| 1:11.00 | 2130 | 4.40 | These three end in b. Their first difference decides their order. | These rows end in b, and are in order. |
| 1:15.40 | 2262 | 5.30 | Put the b in front, and the same letters decide: they stay in order. | Put b in front: the same letters still decide. |
| 1:20.70 | 2421 | 5.50 | Start at row fourteen, the text's own. Follow its line down to the letter. | Start at row 14. Follow the line down, and write the letter. |
| 1:26.20 | 2586 | 9.90 | Above each letter stands the one that follows it in the text. Go straight up, and down the next line. Every step writes one letter. | Straight above stands the next letter of the text. |
| 1:36.10 | 2883 | 4.70 | Thirty-three steps visit every row, and write the text in order. | 33 steps write all 33 bytes, in order. |

### Wait: 1:40.50 to 2:01.50, frames 3015 to 3644

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 1:40.80 | 3024 | 5.80 | In memory, this is a table: the next row's number, packed with this row's letter. | In memory, each row holds the next row's number and a letter. |
| 1:46.60 | 3198 | 5.10 | It jumps all over the table, and each load waits for the last. | Each entry names the next row, so every step must wait. |
| 1:51.70 | 3351 | 5.60 | bzip2 uses that wait to expand counts and update the checksum; lbzip2, on every thread. | bzip2 works during the wait; the parallel lbzip2, on many blocks. |
| 1:57.30 | 3519 | 4.70 | But in each block, every row still gets its own visit. | Still, every row gets a visit of its own. |

## 4. Rows that travel together (2:01.50 to 2:27.50)

### Ribbons: 2:01.50 to 2:27.50, frames 3645 to 4424

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 2:02.00 | 3660 | 4.60 | Six n's start side by side, and land side by side. | Six equal letters, side by side, land side by side. |
| 2:06.60 | 3798 | 4.60 | One shift moves all six rows: one ribbon, not six lines. | One shift moves them all: 12 places to the left. |
| 2:11.20 | 3936 | 5.50 | Long runs become ribbons. Rows of short runs are kept, and the text's own row. | Long runs become ribbons. Rows of short runs are kept. |
| 2:16.70 | 4101 | 6.40 | In a real block, about seven per cent of runs hold ninety per cent of the rows. | In a real block, 6.7% of the runs hold 90% of the rows. |
| 2:23.10 | 4293 | 4.80 | Can we work out where whole ribbons lead, without walking a single row? | Can whole ribbons be joined, without walking the rows? |

## 5. First return (2:27.50 to 4:46.40)

### Return: 2:27.50 to 2:44.50, frames 4425 to 4934

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 2:27.90 | 4437 | 5.00 | Read from a kept row until you return to one: a return word. | Read until you return to a kept row: one return word. |
| 2:32.90 | 4587 | 4.00 | But the decoder does not have this text yet. | The decoder does not have this text yet. |
| 2:36.90 | 4707 | 3.80 | mibz2 finds all six words without taking this walk. | mibz2 finds all six words without this walk. |
| 2:40.70 | 4821 | 5.00 | They will be collected here, one place for each kept row. | Six places open, one for each kept row. |

### Joins: 2:44.50 to 3:50.00, frames 4935 to 6899

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 2:45.70 | 4971 | 6.80 | The last six rows end in a. The letter above, next in the text, is n. | Six times, a is followed by n. |
| 2:52.50 | 5175 | 4.60 | Six a's moved at once. That closed six steps across the text. | One join. Six places in the text. |
| 2:57.10 | 5313 | 5.60 | Again: this space is always followed by b. |  |
| 3:02.70 | 5481 | 7.00 | Now three rows meet a ribbon of six. Only half of it is theirs, so it is cut. | Three rows meet a ribbon of six. |
| 3:09.70 | 5691 | 7.20 | The text gives the reason: three of the an's come after a b, and three after an n. | Three of the six an follow a b, and three follow an n. |
| 3:16.90 | 5907 | 3.70 | When the widths agree, both are used up. | Equal widths: nothing is left over. |
| 3:20.60 | 6018 | 3.40 | Each block carries its word, and the words grow. |  |
| 3:24.00 | 6120 | 3.70 | These three rows are kept, so their steps stay. |  |
| 3:27.70 | 6231 | 6.40 | Now the block is wider. Two bananas are followed by a comma, one by an exclamation mark. | Two bananas are followed by a comma, one by an exclamation mark. |
| 3:34.10 | 6423 | 5.60 | The rest go the same way. A ribbon is one entry, whatever its width. |  |
| 3:39.70 | 6591 | 5.80 | So a long run costs no more than a short one. That is the gain. | What a join costs does not depend on its rows. |
| 3:45.50 | 6765 | 4.90 | Fourteen joins make this map: six kept rows, each with its word. | 14 joins make this map: six hops, not 33. |

### Expand: 3:50.00 to 4:10.00, frames 6900 to 7499

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 3:50.40 | 6912 | 6.60 | Is it really the same walk? Open one word, and put it back into the text. | Open one word, and check it. |
| 3:57.00 | 7110 | 5.10 | The original walk took nine steps here, past eight rows not kept. | Nine steps, one word, no kept row between. |
| 4:02.10 | 7263 | 4.10 | The other words fill the rest: every letter once, in place. | Every letter is back, once, in its place. |
| 4:06.20 | 7386 | 4.60 | This is first-return induction. A model of it is proved in Lean. | This method is called first-return induction. |

### Loop: 4:10.00 to 4:20.00, frames 7500 to 7799

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 4:10.80 | 7524 | 5.00 | If a text repeats exactly, a ribbon can land where it started. | If a text repeats, a ribbon can end where it began. |
| 4:15.80 | 7674 | 4.70 | No walk enters, so it goes. One word stays, written three times. | The loop is dropped. One word stays. |

### Tape: 4:20.00 to 4:46.40, frames 7800 to 8591

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 4:20.50 | 7815 | 5.10 | In memory, joining two words copies both to the end of a tape. | Joining two words copies both to the end of a tape. |
| 4:25.60 | 7968 | 5.00 | A word is then two numbers and a letter. Rows can share it. | Each word is a start, a length and one letter. |
| 4:30.60 | 8118 | 4.40 | In a real block, eleven thousand joins leave one step in ten. | Here 11,215 joins turn 899,931 steps into 89,874 hops. |
| 4:35.00 | 8250 | 3.90 | A long run takes about three joins, whatever its length. | Joins depend on long runs, not on rows. |
| 4:38.90 | 8367 | 8.00 | This map is not free. Where runs are short, as in prose, mibz2 visits every row, in thirty-two places at once. | This map is not free. With short runs, as in prose, mibz2 visits every row instead. |

## 6. Six hops (4:46.40 to 5:32.40)

### Tour: 4:46.40 to 5:08.40, frames 8592 to 9251

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 4:46.90 | 8607 | 4.30 | Match the letters once more, now for the kept rows alone. | Match the letters once more, now only six. |
| 4:51.20 | 8736 | 5.20 | Then the walk is the old one: down, write, straight up, and on. | Then take the same walk, word by word. |
| 4:56.40 | 8892 | 4.20 | Six hops, and the text is whole. | Six hops instead of 33 steps. |
| 5:00.60 | 9018 | 8.20 | The real block takes almost ninety thousand hops. They still wait, so twelve walkers take turns on one thread. | On the real block, 89,874 hops: twelve walkers take turns on one thread. |

### Settle: 5:08.40 to 5:32.40, frames 9252 to 9971

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 5:08.80 | 9264 | 5.80 | A short word is copied as sixteen bytes. The next copy covers the spare ones. | A short word takes a 16-byte copy. The next one covers the spare bytes. |
| 5:14.60 | 9438 | 5.80 | The last word is a count for the letter before it: two more exclamation marks. | The last word is a count: two more of the letter before it. |
| 5:20.40 | 9612 | 4.40 | The finished text's checksum must equal the stored one. It does. | The finished text must have the stored checksum. |
| 5:24.80 | 9744 | 8.10 | Both decoders give the same bytes. One waited thirty-three times. The other made fourteen joins, and waited six times. | The same bytes, by another path: 14 joins, then six waits instead of 33. |

## 7. Where the work goes (5:32.40 to 6:02.40)

### Work: 5:32.40 to 6:02.40, frames 9972 to 10871

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 5:32.90 | 9987 | 5.30 | In the real block, one row in ten is kept, and the table shrinks. | A real block: of 899,931 rows, 89,874 are kept. |
| 5:38.20 | 10146 | 6.20 | Most hops write one letter. One hop in thirteen writes a long word: most of the text. | Most hops write one letter. 7.5% of them write 86% of the text. |
| 5:44.40 | 10332 | 5.20 | This long word is stored once, and written a hundred and sixty-one times. | These 320 letters are written 161 times. |
| 5:49.60 | 10488 | 5.40 | Building the map cost this thread more than following it and writing the text. | On one thread, building the map cost more than following it. |
| 5:55.00 | 10650 | 7.90 | A tenth of the steps is not a tenth of the time: the map must be built, and the rest remains. | Ten times fewer steps is not ten times faster: building the map takes time, and the rest stays. |

## 8. Three ways to call it (6:02.40 to 7:09.60)

### Lanes: 6:02.40 to 6:46.60, frames 10872 to 12197

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 6:02.90 | 10887 | 4.50 | The same decoder has three calls, and each has its own wait. | One decoder, three calls. Each waits for something different. |
| 6:07.40 | 11022 | 5.60 | Here one thread reads the codes in order, to find where each block ends. | In this call, one thread finds every block, in order. |
| 6:13.00 | 11190 | 5.40 | The workers catch up, and the curve goes flat. This release changed nothing there. | From eight threads on, the workers wait for that one thread. |
| 6:18.40 | 11352 | 5.80 | All threads first search the file for the blocks' marks; then each takes its own. | In memory, the threads first find every block; then each takes its own. |
| 6:24.20 | 11526 | 4.40 | With few threads, the previous release still read memory as a stream. | With few threads, 0.5.35 still took the stream’s way. |
| 6:28.60 | 11658 | 4.90 | One large result needs new memory. The first two calls reuse small buffers. | One large result also needs new memory, page by page. |
| 6:33.50 | 11805 | 6.10 | These are sizes, not thread counts: one, four and eight copies of the same file. | ×1, ×4, ×8: one file of Wikidata JSON, once, four and eight times over. |
| 6:39.60 | 11988 | 8.00 | Past one gibibyte, the old version started again: three gigabytes a second in all. The new one does six. | Past 1 GiB of result, 0.5.35 had to start again. 0.5.36 does not. |

### Guide: 6:46.60 to 7:02.60, frames 12198 to 12677

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 6:47.60 | 12228 | 3.00 | A pipe or a file: BzReader parallel. |  |
| 6:50.60 | 12318 | 2.60 | A file in memory: parallel in memory. |  |
| 6:53.20 | 12396 | 4.00 | One result, in one piece: decode parallel, all at the end. |  |
| 6:57.20 | 12516 | 2.00 | One thread: BzReader new. |  |
| 6:59.20 | 12576 | 3.90 | If your program pushes the data in: StreamDecoder. |  |

### Close: 7:02.60 to 7:09.60, frames 12678 to 12887

| starts | frame | room | narrator | on screen |
|---|---|---|---|---|
| 7:03.10 | 12693 | 6.50 | A return word: the text from one kept row to the next. | A return word is the text from one kept row to the next. |
