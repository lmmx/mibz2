# Narration rewrite: working copy

This is the one document we edit, and it stays on this branch with the film. The film has
since been cut again; see the journal at the end. Old times are given
only to find the matching picture; they do not limit the new script.

## What went wrong

The film starts, and stays, in medias res. It names things before the viewer has a reason to want them, and it moves on
before they have looked.

- **It never pauses.** 82 lines, back to back, about 5 seconds each and 150 words a minute, as fast in Joins as elsewhere.
- **It says everything twice, differently.** 72 lines have a caption on screen, and no caption matches its line. Voice and
  caption together come to about 250 words a minute, over a moving diagram.
- **It gives events without reasons.** Rows are "kept" at 2:11, but the reason, that a join costs the same however wide it
  is, comes at 3:39. Move-to-front is shown working, but not why anyone would do it.
- **It never states its own thread.** The storyboard is organised around waiting. The narration never tells the viewer so.
- **The practical part arrives as a surprise.** Nothing before 6:02 says the film will help you choose a call, so the
  benchmarks look like release notes.

## What we want instead

**One question runs through the film: what is the decoder waiting for?**

| part | the viewer's question | what they leave with |
|---|---|---|
| 1. The promise | Why should I watch this? | Undoing bzip2 means waiting. We will remove most of it, then see which call suits you. |
| 2. The sort | Why would anyone scramble a text? | Sorting puts equal letters together, and those are cheap to store. |
| 3. The wait | Why is unscrambling slow? | Each step's address is inside the step before. |
| 4. The idea | Must we take every step? | Neighbours travel together, so one join can replace many steps. |
| 5. The joins | Does that really work? | Yes: 14 joins, six stops, the same text. |
| 6. The payoff | What did we gain? | The same walk, much shorter. The map has a cost, so it suits some data and not other data. |
| 7. Your program | What should I expect, and which call do I use? | Each call has its own remaining wait. Match it to what you have. |

Parts 2 to 6 explain the abstraction. Part 7 is practical, and part 1 promises it.

**Rules for the script**

1. The need comes before the name. A term is spoken only once the viewer has seen the thing.
2. One new idea at a time, followed by a beat.
3. The voice gives the reason. The caption is a short label or a number, or is absent. They never say the same thing in
   different words.
4. Exact figures belong on screen. The voice says "about ninety thousand".

## Stage directions

| mark | meaning |
|---|---|
| `[BEAT 1]` | silence, in seconds: let a sentence settle |
| `[LOOK 4: ...]` | silence while the picture does the explaining; says what the eye should be following |
| `[CAPTION: ...]` | the only words on screen during that passage |

Marks are not spoken. Speech is planned at 130 words a minute.

Draft 1 is 938 words at about 9 minutes 30 seconds, of which 2 minutes 15 are silence. The film now is 1,068 words in 7:10.

---

# Draft 1

## 1. The promise (picture: Opening, old 0:00)

[LOOK 2: title and the line of letters]

bzip2 makes files small by scrambling them first. To get your text back, a decoder has to unscramble it, and the usual way
is one letter at a time, each step waiting for the last.

[LOOK 3: the dot takes 33 small steps]
[CAPTION: 33 steps]

mibz2 does most of that work in groups, so far fewer steps are left to wait for.

[LOOK 3: six long arcs]
[CAPTION: 6 hops]

We'll see where those six come from, and then what it means for your program: what speed to expect, and which call to use.

[BEAT 1.5]

## 2. The sort: why scramble a text? (Arrange and Unpack, old 0:09)

Take our text, and write it out again and again, each time moving the first letter round to the end. Then sort the rows,
like words in a dictionary.

[LOOK 4: rows appear, then sort]
[CAPTION, at the end of the text: +2 = two more of the same]

Look at the rows that begin with n. In this text an n always follows an a, and because each row wraps around, that a is at
the far end.

[LOOK 3: the six rows, n at one end and a at the other]

So the sort has gathered six a's in the last column. bzip2 keeps only that column, and the number of the row we started
from.

[CAPTION: the last column, and row 14]
[BEAT 1.5]

This is cheap to store, because the same few letters keep coming back. bzip2 lists its letters with the most recent at the
front, and stores a place in the list, which is usually a small number.

[LOOK 4: one letter is picked, written, and moves to the front]
[CAPTION: move-to-front]

Reading those numbers back gives us the column again. It has all the right letters, in the wrong order.

[LOOK 2: the remaining codes run through quickly]

## 3. The wait: why is unscrambling slow? (Walk and Wait, old 1:05)

To put them in order, we need to know which letter follows which. Sort the column, and we have the first letter of every
row as well as the last. Equal letters keep their order, so we can link each letter at the top to the same letter below.

[LOOK 3: the sorted copy rises, and the lines are drawn]

Now start at row fourteen. Follow its line down, and write the letter. Straight above is the letter that comes next, so go
up, and follow that line down.

[LOOK 5: three slow steps, no caption]

Keep going, and the text comes back.

[LOOK 3: the remaining steps, speeding up]
[CAPTION: 33 steps]

But the number of the next row is stored in the row we are visiting. Until that arrives from memory, we don't know where
to go.

[LOOK 3: one load ends, the next begins]
[CAPTION: each step waits for the one before]

A real block can have nine hundred thousand rows.

[BEAT 2]

## 4. The idea: must we take every step? (Ribbons, old 2:01)

Look again at the six n's. They start side by side, and they land side by side.

[LOOK 3: only the six lines are lit]

So we can treat them as one ribbon.

[LOOK 2: the lines close up into a ribbon]

Moving a ribbon costs the same whether it is six rows wide or six thousand. Everything that follows depends on that.

[BEAT 2]

It only pays when the ribbon is wide, so where a run of letters is short, we leave its rows alone. Those are the gold ones,
along with the row where the text starts.

[LOOK 3: ribbons form, six rows turn gold]
[CAPTION: gold rows are kept]

In this real block, a few wide ribbons hold nine tenths of the rows.

[LOOK 3: the real block]
[CAPTION: 6.7% of runs hold 90% of rows]

## 5. The joins (Return, Joins and Expand, old 2:27)

Start at a gold row, and read until you first come back to a gold row.

[LOOK 3: the arc over "a banana,"]

That stretch is called a return word. Six gold rows give six words, and together they make the whole text.

[CAPTION: return word: from one gold row to the next]
[BEAT 2]

With those words, we could cross the text in six hops. But the decoder doesn't have the text yet, so it has to build them
from the ribbons.

[BEAT 1]

The last six rows end in a, and begin with n. So in the text, each of these a's is followed by an n.

[LOOK 3: one column traced from a up to n]

So we can pick up all six a's, and set them down on their n's.

[LOOK 5: the block lifts, moves and lands; six gaps close in the text]
[CAPTION: 1 join, 6 steps gone]

One move, and six steps of the walk are gone.

[BEAT 2]

The same again: each of these spaces is followed by a b.

[LOOK 3: join 2, no caption]

Now three rows meet a ribbon that is six wide.

[LOOK 2: three against six]

The text shows why. "an" appears six times, three times after a b and three after an n. Only the first three belong here,
so we cut the ribbon.

[LOOK 4: the cut, then the join]

From here on it's the same few moves. Watch the words grow.

[LOOK 10: joins 4 to 14, no voice and no caption; only the counters]

Fourteen joins, and only the gold rows are left, each with its word.

[LOOK 3: the six columns spread out and stop]
[CAPTION: 14 joins, 6 words]

Lay one of them back on the text, and it is exactly the stretch the old walk would have written.

[LOOK 4: the word unfolds, the old walk is retraced above it, and the other words fill the rest]

This is first-return induction, and it gives the film its name.

[CAPTION: first-return induction]
[BEAT 2]

## 6. The payoff (Tour, Settle and Work, old 4:46)

Now we take the walk again. The rule is the same as before, but each line has a whole word on it.

[LOOK 5: six hops, no caption]

Six hops, so only six waits.

[LOOK 3: the old walk above, the new one below]
[CAPTION: 33 waits, or 14 joins and 6 waits]

On the real block, eleven thousand joins turn nine hundred thousand steps into about ninety thousand hops.

[LOOK 4: the real block falls in 11,215 joins]
[CAPTION: 899,931 steps → 89,874 hops]

That's a tenth of the steps, but it isn't ten times faster. The joins take time too, and the rest of the decoding is still
there to do.

[LOOK 3: one thread's time, in parts]

So the data matters. Long runs, as in this Wikidata file, repay the cost. Where runs are short, as in prose, mibz2 visits
every row instead, in many places at once.

[BEAT 1.5]

## 7. Your program: what to expect, and which call to use (Lanes and Guide, old 6:02)

A large file has many blocks, so threads can share them. What they wait for depends on how you hand over the file.

[LOOK 2: the three names]

If your data arrives as a stream, use the parallel reader. Nobody can tell where a block ends until it has been read, so one
thread reads ahead for all the others.

[CAPTION: BzReader::parallel]
[LOOK 2: the lanes]

More threads help until they catch up with that reader. On this machine, that's at about eight.

[LOOK 3: the curve goes flat]
[CAPTION: 5.7 GB/s]

If the whole file is already in memory, use the in-memory reader. The threads can find the blocks themselves, so all ten
cores stay busy.

[CAPTION: BzReader::parallel_in_memory]
[LOOK 3: the second curve climbs past the first]
[CAPTION: 7.8 GB/s]

Both hand you the output a piece at a time. If you need it all in one piece, use decode parallel. It needs memory for the
entire result, and you wait until all of it is done.

[CAPTION: decode_parallel]
[LOOK 2: a few small buffers, against one long result]

These speeds are for highly repetitive data. Prose is several times slower, so measure with your own.

[LOOK 7: the finished table, no voice]

## 8. Close (old 7:02)

bzip2 scrambles a text to make it small. Getting it back used to mean waiting at every row. Join the rows that travel
together, and there is much less left to wait for.

[LOOK 4: both walks on the text, then end]

---

## What this asks of the picture

Nothing needs a redesign.

- **Holds:** the `LOOK` times set the new scene lengths, chiefly in Joins.
- **Captions:** replace with the ones above, and show nothing elsewhere.
- **Reorder:** show the real block's joins (now in Tape) after the six hops.
- **Cut from the film, keep on the page:** the code tables that change every 50 codes, bzip2 and lbzip2's use of the wait,
  the loop, the tape, the 16-byte copy, the long word written 161 times, and the 0.5.35 comparisons.
- **Title card:** lead with "How mibz2 undoes bzip2". "First return" means nothing until part 5.
- **Table:** keep the platform note on screen. The second and third calls search for blocks only on x86-64 Linux, as a rule
  with eight or more cores.

## Where each term is earned

| term | the viewer first sees | then hears the name |
|---|---|---|
| last column | the a's gathered at the row ends | part 2 |
| move-to-front | why recent letters should be close at hand | part 2, on screen only |
| ribbon | six lines moving as one | part 4 |
| gold (kept) row | why narrow runs aren't worth moving | part 4 |
| return word | the arc from gold to gold | part 5 |
| join | the six a's set down on their n's | part 5 |
| first-return induction | the finished map, checked against the text | end of part 5 |

## Journal

Decisions, and what is still open. Comments on the drafts go here, not on the pull request.

### 24 December 2026

**Decided by Louis**

- The fault is in medias res: the viewer is thrown into things unexplained. The cure is a narrative arc.
- The part on the calls is practical. It shows what to expect, which is why the benchmarks are there, and when to use what.
  Other parts explain the abstraction behind terms such as "first return" and "move to front".
- The script has stage directions for pauses, wherever the audience needs time to take in the picture.
- Re-rendering is allowed, but nothing is rewritten or redrawn for its own sake. The content is conceptually good.
- The voice is generated again from the subtitles once the script is settled.
- Everything about the rewrite is kept on this branch, in this file.

**Proposed in draft 1, not yet agreed**

- The one question, "what is the decoder waiting for?", as the thread.
- About 9 minutes 30 seconds. If that is too long, trim part 2 first, since the main idea needs it least.
- The cuts, the reordering and the title card under "What this asks of the picture".

**Next:** read part 5, the joins, aloud. It is the hardest part, so it tests the approach.

**Later the same evening**

- Louis asked for new subtitles, no chapter over two minutes, and a new video.
- Draft 2 replaces the wording of draft 1 above. It is now [`narration.srt`](narration.srt) and [`SCRIPT.md`](SCRIPT.md).
- Draft 1's part 5 was about 2 minutes 26 seconds. It is now shared between "First return", "The joins" and the start of
  "What did we gain?". The longest chapter is 1 minute 45 seconds.
- Louis generated the voice from draft 2, and the picture is cut to it in [`src/cut.rs`](src/cut.rs): 10 minutes 51 seconds.
- The videos and the recording stay out of git. `tools/deliver.py --master M --voice V` makes the film and one file for
  each chapter.

**Waiting for Louis to watch the film**

- `docs/site/concepts/film.md`, its pictures and its small copy of the film still show the old cut. They change once he has
  signed off.
- `tools/stills.json` still names the scenes of the old cut, so `tools/deliver.py` without `--voice` cannot take the page's
  pictures until it is updated with the page.

## Review of the second cut, 25 December

**Louis, on chapters 1 and 2:** far too slow, with gaps so long that the narrator seems to have finished; too little content;
the rotation of the text is described too vaguely; "bzip2" is said as three words; one phrase is unintelligible; "that a is" is
heard as "a, i". The length is fine, but it has to be filled with content.

**What the recording shows** (word times from a transcript, silences below -45 dB)

- 323 of its 648 seconds are silent: 146 between the lines and 177 inside them. 39 of the 65 lines have a gap of more than
  1.5 seconds in the middle.
- While the voice speaks, it runs at about 197 words a minute. So it is hurried and slow at once.
- Both come from the subtitles. Each line had a fixed slot, longer than the line needed, and the voice filled it with
  silence, or with words that are not in the script: "tick a better" at 0:58, and "to make the law of the walker gone" at 5:57.

**What was wrong with the script**

- It named what happens and left out why. The rotations, the reason that equal letters keep their order, and the memory table
  were each reduced to a phrase, though the scenes draw them.
- Short lines, each timed alone, cannot carry an argument from one sentence to the next.
- A single letter such as "a" is ambiguous when spoken. Letters are now capitals, and never stand before "is".

**Draft 3** is [`narration-voice.txt`](narration-voice.txt): 1,696 words in twelve chapters, an estimated 11 to 12 minutes, the
longest chapter about a minute and a half.

- It has no time slots. The voice reads whole paragraphs at its own pace, and the picture is cut to the result.
- A pause is at most about two seconds, only where something moves that has to be watched, and it is added in the cut.
- It brings back drawn passages that the second cut left out: the rows that end in b, the count codes and the twelve walkers.
- For the voice, "bzip2" is spelled "beezip two" and "mibz2" is spelled "mibbs two".

**The first recording of draft 3** (transcribed with two models)

- Chapters 4, 5, 6, 7 and 11 match the script. The film is cut to them, sentence by sentence.
- Chapters 1, 2, 3, 8, 9 and 12 were garbled speech, and chapter 10 lacked two and a half sentences.
- In "The joins" the cut of the ribbon now comes before its reason, as in the picture.

**The second recording of those seven**

- Chapters 8, 9 and 10 match the script.
- Nonsense was cut from the recordings: the first 5.05 seconds of chapter 1 and 1.6 of chapter 12, 33.78 to 42.6 in chapter 2,
  6.78 to 11.55 and everything after 33.75 in chapter 3.
- Two passages were lost with it. Chapter 2 said, after "This is the Burrows-Wheeler transform", "and the reason for doing it is
  the last column". Chapter 3 said "so two special codes simply count how many more of it to write. That's how a run of six N's
  takes only three codes." A caption stands in for the second.
- Chapter 3 ends with two sentences from the recording of draft 2 (128.45 to 134.4 seconds), by the same voice.
- [`narration-voice.txt`](narration-voice.txt) has the words as they are heard in the film.
- The film is 10 minutes 8 seconds. The longest chapter is 1 minute 20 seconds.

**Waiting for Louis to watch the film.** The website still has the first cut.
