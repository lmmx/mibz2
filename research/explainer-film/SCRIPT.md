# Narration script

The film is silent. This is what a narrator would say, with the caption that is on screen at the same time.
Written by `cargo run --release --bin words script`; a test compares the two.

## 1. Two ways through a text (0:00 to 0:09)

| time | narrator | on screen |
|---|---|---|
| 0:00 | Undoing bzip2's sort is a walk through the text, step by step. | An ordinary decoder walks this text in 33 steps. |
| 0:04 | mibz2 makes the same journey in six hops. Here is how. | mibz2 crosses it in six hops. This is how. |

## 2. How bzip2 arranges a text (0:09 to 1:03)

| time | narrator | on screen |
|---|---|---|
| 0:09 | bzip2 shortens long repeats first: six exclamation marks become four, and a count. | First, long repeats: four equal letters, then a count. |
| 0:14 | Then it writes out every rotation of the text and sorts them, like words in a dictionary. | Write out every rotation, then sort them. |
| 0:21 | Rows that begin alike stand together. These six begin with n, and each follows an a. | Rows that begin alike often have the same letter before them. |
| 0:26 | Only the last column is kept, and the number of the text's own row: fourteen. | Keep only the last column, and row number 14. |
| 0:31 | Its runs are cheap to write: sixty-six bits in all. | Its runs pack into 66 bits. |
| 0:35 | Decoding begins with those bits. A table says where each code ends. | To decode, read one code at a time. |
| 0:40 | Most codes name a place in a list. Its letter is written, and moves to the front. | A code picks a letter from the list. The letter moves to the front. |
| 0:45 | Two codes, A and B, are digits of a count: write the front letter again, that many times. | Codes A and B count repeats of the front letter. |
| 0:53 | A real block has several code tables. A list says which one serves each fifty codes. | In a real block, the code table can change every 50 codes. |
| 0:58 | And here is the last column again. It is not the text yet. | This is the last column again, not yet the text. |

## 3. The ordinary way back (1:03 to 1:57)

| time | narrator | on screen |
|---|---|---|
| 1:03 | Sort the column's letters once more and you have the first letter of every row. Equal letters keep their order. | Sort these letters. Equal letters keep their order. |
| 1:10 | These three rows end in b and are in order. Move the b to the front: they still are. | Move each b to the front: the rows are still in order. |
| 1:16 | Start at row fourteen, the text's own row. Follow its line down to the same letter. | Start at row 14. Follow the line down, and write the letter. |
| 1:21 | That letter belongs to the next row. Go straight up, and follow the next line. Every step writes one letter. | Then straight up, and down the next line. |
| 1:31 | Thirty-three steps visit every row once, and write the text in reading order. | 33 steps write the 33 letters, in order. |
| 1:36 | In memory, the diagram is one table. An entry packs the next row's number with this row's letter. | In memory, each row is one number: the next row, and a letter. |
| 1:42 | The walk jumps all over the table, and each load has to wait for the last. | The next address is inside the answer, so each step waits. |
| 1:47 | lbzip2 expands counts and updates the checksum during that wait, and decodes a block on every thread. | lbzip2 works during the wait, and decodes many blocks at once. |
| 1:52 | But within each block, every row still gets a visit of its own. | Still, every row gets a visit of its own. |

## 4. Rows that travel together (1:57 to 2:22)

| time | narrator | on screen |
|---|---|---|
| 1:57 | Six n's start side by side. Keeping their order, they land side by side. | Six equal letters, side by side, land side by side. |
| 2:02 | One shift moves all six rows: one ribbon, not six lines. | One shift moves them all. |
| 2:05 | Every long run is such a ribbon. The rows of short runs are kept as they are. | Long runs become ribbons. Short runs are kept. |
| 2:11 | In a real block, seven runs in a hundred are long, and hold ninety per cent of the rows. | In a real block, 6.7% of the runs hold 90% of the rows. |
| 2:17 | Can we work out where whole ribbons lead, without walking a single row? | Can whole ribbons be joined, without walking the rows? |

## 5. First return (2:22 to 4:36)

| time | narrator | on screen |
|---|---|---|
| 2:22 | Read from one kept row until the next. What you read is its return word. | From one kept row to the next: a return word. |
| 2:27 | Six kept rows, six words. mibz2 finds them all without this walk. | mibz2 finds all six words without this walk. |
| 2:31 | They will be collected here, one place for each kept row. | They will be collected here. |
| 2:36 | The last six rows all end in a. The letter above, the next in the text, is an n. | Six times, a is followed by n. |
| 2:43 | All six a's moved at once. In the text, that closes six steps, far apart. | One join. Six places in the text. |
| 2:47 | Again: this space is always followed by b. |  |
| 2:53 | Now three rows meet a ribbon of six. Only half of it is theirs, so it is cut. | Three rows meet a ribbon of six. |
| 3:00 | The text gives the reason: three of these an's come after a b, and three after an n. | Three of these follow a b, and three follow an n. |
| 3:07 | When the widths agree, both are used up. | Equal widths: nothing is left over. |
| 3:11 | Each block carries its word along, and the words grow. |  |
| 3:18 | Now the block is wider. Two bananas are followed by a comma, one by an exclamation mark. | Two are followed by a comma, one by an exclamation mark. |
| 3:24 | A join costs the same for one row as for thousands. That is why long runs are joined, and short ones kept. | A join costs the same for one row or for many. |
| 3:34 | Fourteen joins, and six kept rows are left, each with its whole word. | 14 joins, and 33 steps have become six. |
| 3:39 | Is it really the same walk? Open one word, and put it back into the text. | Open one word, and check it. |
| 3:46 | The original walk took nine steps here, past eight rows that were not kept. | Nine steps, one word, no kept row between. |
| 3:51 | The other words fill the rest: every letter once, in its own place. | Every letter is back, once, in its place. |
| 3:55 | It is called first-return induction. Each join is proved, in Lean, to change no return. | This is first-return induction. |
| 4:00 | In a text that repeats exactly, a ribbon can land just where it started. | If a text repeats exactly, one ribbon ends where it began. |
| 4:05 | Nothing leads into it, so it goes. One word remains, written three times. | No walk ever enters it. It is dropped. |
| 4:10 | The decoder stores no towers. A join copies both words to the end of a tape. | A join copies both words to the end of a tape. |
| 4:15 | A word is then two numbers, a start and a length, and rows can share it. | Then a word is only a start and a length. |
| 4:20 | On the real block, eleven thousand joins do for nine hundred thousand rows. | A real block: 899,931 rows go in 11,215 joins. |
| 4:25 | Their number follows the runs. One join can move thousands of rows. | Joins follow the runs, not the rows. |
| 4:28 | Building this map is not free. With too few long runs, as in prose, mibz2 walks the ordinary table. | This map is not free. With too few long runs, mibz2 takes the ordinary walk. |

## 6. Six hops (4:36 to 5:22)

| time | narrator | on screen |
|---|---|---|
| 4:36 | Each word arrives at a letter. Match the letters to the kept rows. | Match the letters once more, now only six. |
| 4:40 | Then the walk is the old one: down, write, straight up, and on. | Then take the same walk, word by word. |
| 4:46 | Six hops, and the text is whole. | Six hops instead of 33 steps. |
| 4:50 | The real block takes almost ninety thousand hops. They still wait, so twelve walkers take turns on one thread. | On the real block, 89,874 hops: twelve walkers take turns on one thread. |
| 4:58 | A short word is copied as a full sixteen bytes. The next copy covers the spare ones. | A copy writes 16 bytes. The next one covers the spare ones. |
| 5:04 | The last word is a count, two more of the same. The run crosses a seam. | The last word is a count: the run goes on across the seam. |
| 5:10 | The stored checksum is that of the finished text. It matches. | The checksum covers the finished text, and it matches. |
| 5:14 | Both decoders give the same bytes. One took 33 steps, each waiting for the last; the other, fourteen joins and six hops. | The same bytes, by another path: 14 joins and six hops, not 33 steps that wait. |

## 7. Where the work goes (5:22 to 5:52)

| time | narrator | on screen |
|---|---|---|
| 5:22 | In the real block, one row in ten is kept, and the table shrinks with them. | A real block: of 899,931 rows, 89,874 are kept. |
| 5:27 | Five hops in six write one letter. But one in thirteen writes a long word: most of the text. | Most hops write one letter. 7.5% of them write 86% of the text. |
| 5:34 | This word of 320 letters is stored once and written 161 times. | These 320 letters are written 161 times. |
| 5:39 | Building the map takes 29 per cent of one thread's time; following it and writing, 26. | On one thread, building the map costs more than following it. |
| 5:44 | A tenth of the steps is not a tenth of the time. Every byte is still unpacked, written and checked. | Ten times fewer steps is not ten times faster: every byte is still unpacked, written and checked. |

## 8. Three ways to call it (5:52 to 6:58)

| time | narrator | on screen |
|---|---|---|
| 5:52 | The same decoder can be called in three ways. Each has its own wait. | One decoder, three calls. Each waits for something else. |
| 5:57 | In a stream, one thread reads the codes in order: nothing says where the next block starts. | A stream has one reader: it must find every block in order. |
| 6:02 | The workers catch up with it, and the curve goes flat. Version 0.5.36 left that reader alone. | From eight threads on, the workers wait for it. |
| 6:08 | If the whole file is in memory, every thread searches for its own block, and the curve climbs. | In memory, every thread can look for a block of its own. |
| 6:14 | One large result needs new memory, touched page by page. A reader reuses a few small buffers. | One large result also needs new memory, page by page. |
| 6:19 | These are sizes, not thread counts: one, four and eight copies of the same file. | ×1, ×4, ×8: the same file, once, four and eight times over. |
| 6:25 | Past one gibibyte, the old version started again. The new one does not. | Past 1 GiB, 0.5.35 had to start again. 0.5.36 does not. |
| 6:31 | A pipe, a socket or a file: BzReader parallel. |  |
| 6:34 | The whole file in memory: parallel in memory. |  |
| 6:37 | One result in one piece: decode parallel. Nothing to read until it is done. |  |
| 6:43 | One thread: BzReader new. |  |
| 6:45 | And if your program pushes the data in: StreamDecoder. |  |
| 6:52 | A return word: the text between two kept rows. | A return word is the text between two kept rows. |
