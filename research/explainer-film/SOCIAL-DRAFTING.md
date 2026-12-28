# Drafting the mibz2 film thread

[Review mibz2 Comments](https://chatgpt.com/share/6b323228-cb04-83ed-b30e-87899c2c67f8) · [Film and transcript](https://lmmx.github.io/mibz2/concepts/film/) · [Published thread](SOCIAL.md)

Louis Maddox and ChatGPT, December 2026. The conversation begins with a review of the narration and follows the drafting of the posts that accompanied the film’s 17 chapters.

## Reading the record

The 146 numbered messages below preserve the shared conversation in order. The numbers, speaker headings and index are editorial additions. Use the message numbers to cite a passage. Quotations from other conversations remain within the messages that introduced them.

This is a drafting record. It includes rejected wording, provisional figures and claims that the speakers later revisited. See [SOCIAL.md](SOCIAL.md) for what went out. The four download links in messages 004, 006 and 008 refer to the original chat workspace. The linked files are outside this transcript.

## Index

| Messages | Discussion |
| --- | --- |
| [001–008](#001-louis) | Review of the script and recording |
| [009–012](#009-louis) | Opening post and chapter 1 · The promise |
| [013–022](#013-louis) | Chapters 2–3 · Sorting the rotations and packing the last column |
| [023–024](#023-louis) | Proposed continuation through chapter 17 |
| [025–028](#025-louis) | 4 · What comes next? |
| [029–036](#029-louis) | 5 · Finding the right letter |
| [037–038](#037-louis) | 6 · Why it’s slow |
| [039–042](#039-louis) | 7 · Rows that travel together |
| [043–048](#043-louis) | 8 · Which rows do we keep? |
| [049–062](#049-louis) | 9 · The first return |
| [063–072](#063-louis) | 10 · Joining two ribbons |
| [073–078](#073-louis) | 11 · What goes in each entry? |
| [079–082](#079-louis) | 12 · Six hops |
| [083–094](#083-louis) | 13 · A block from Wikidata |
| [095–108](#095-louis) | 14 · Where does the time go? |
| [109–115](#109-louis) | 15 · Three ways to call it |
| [116–122](#116-chatgpt) | 16 · Choosing a call |
| [123–146](#123-louis) | 17 · Fewer steps |

---

## 001 Louis

can you see the comments on the mibz2 video explainer script etc on the pr at lmmx/mibz2

## 002 ChatGPT

Yes, I can see [PR #4043 — the mibz2 decoder explainer](https://github.com/lmmx/mibz2/pull/4043) and the full [film feedback inventory](https://github.com/lmmx/mibz2/pull/4043#issuecomment-8065049576).

It contains **18 individual comments** from you and **17 standing rules** derived from them, covering:

- Natural spoken language and precise terminology
- Cognitive load and introducing concepts properly
- Narration pacing, pauses and visual dwell time
- Synchronisation of narration and animation
- Progress indicators and independent chapter production

I can also see your overarching criticism that the entire film needs to be systematically reviewed against these principles, rather than fixing individual examples as you encounter them.

The comment says nothing has been re-recorded or re-rendered yet.

## 003 Louis

yeah i wrote the comments claude wrote the rules, can you suggest any more and can you give your own analysis/review of the script

## 004 ChatGPT

I've read both the original 7:09 script that prompted your comments and the latest 10:07 rewrite, including the intervening editorial decisions, animation source and underlying example data.

**I think Claude has identified many of the symptoms, but there's a deeper problem with the instructional design.** The film frequently describes an algorithm from the perspective of someone who already understands it.

I've written a full independent review, including suggested replacement narration and nine additional editorial principles.

**[mibz2\-script\-review\.md](sandbox:/workspace/scratch/07f84578cafa/mibz2-script-review.md)**

## My main criticisms

### 1. The viewer is being taught to follow instructions rather than reason about the algorithm

At 3:07, the revised script says:

> Straight above it is the letter that comes next in the text, so go up, and follow that line down.

But **why is the next letter straight above it?** That's practically the entire intellectual breakthrough of understanding the inverse Burrows–Wheeler transform.

I'd spend considerably more time here. Using the actual example data, I'd narrate it something like this.

> We saved row number fourteen because that's where our text starts. The first character is the letter A. What comes next?
>
> Watch what happens when we move that first letter to the back. The second character comes to the front. We've seen this rotation before. It's row five.
>
> So row five ends with the A we just read, and starts with the character we want. It's a space.
>
> We can see that while the whole square is here. The decoder only has the two outside columns. How can it tell which of the twelve As at the end belongs to us?

Now the viewer has an actual problem they're interested in solving. The explanation of matching equal letters has a purpose.

### 2. The example accidentally teaches a false generalisation

At 4:15:

> Equal letters keep their order, so a run of the same letter always travels together.

The six Ns make this look wonderfully obvious. However, I checked the actual [example trace](https://github.com/lmmx/mibz2/blob/9b86047362f0f1302ed5ec1689225ebcbfed1905/research/explainer-film/fixtures/mini.json).

| Letter | First column positions | Last column positions |
|---|---|---|
| N | 27–32 | 15–20 |
| A | 12–23 | 3–5, 9–11, 27–32 |

The twelve As are together in the first column but split into three groups in the last.

This is a **fantastic teaching opportunity**. Show the viewer where their intuitive generalisation breaks down, then explain exactly what property *is* preserved. It also naturally introduces ribbons and splitting.

### 3. The film squanders its own beautifully chosen example

The six return words in the miniature are actually these.

| Starting row | What the hop writes | Destination |
|---|---|---|
| 14 | `a banana,` | 2 |
| 2 | A single space | 13 |
| 13 | `a banana,` | 1 |
| 1 | A single space | 12 |
| 12 | `a banana!!!!` | 0 |
| 0 | The count byte 2 | 14 |

This is so much more illuminating than the abstract description of a return word.

The fact that **a return word can be a single space** immediately dispels the natural assumption that a word is a linguistic word.

And the count byte at the end gives us a lovely narrative payoff. Remember those six exclamation marks from the beginning? We can finally put them back.

The original script actually included that payoff at 5:14. The rewrite removed it. I'd absolutely restore it.

### 4. The pacing problem persists in a different form

I calculated the following directly from the current subtitle timings.

| Metric | Latest cut |
|---|---:|
| Duration | 10:07.50 |
| Words | 1,659 |
| Overall words per minute | 164 |
| Words per minute within spoken cues | 200 |
| Spoken cues exceeding Claude's proposed 140 WPM limit | 107 of 109 |

Some particularly demanding passages reach approximately 250 WPM.

These are timing estimates from the script, and I haven't listened to the latest recording. Nevertheless, they suggest an important distinction. **A film can simultaneously feel too slow and too hurried.** Long pauses between rapidly delivered intellectual material don't necessarily help comprehension.

## Nine rules I'd add to Claude's seventeen

| Rule | Principle |
|---|---|
| **18. Give every pause a purpose** | Specify what the viewer is meant to locate, compare, predict or absorb during it. |
| **19. Let the viewer solve something** | Demonstrate one step, invite the viewer to predict the next, then confirm it. |
| **20. Preserve visual identity** | When a diagram changes representation, retain recognisable objects, colours and identifiers throughout the transition. |
| **21. Anticipate misconceptions** | Identify the most plausible incorrect interpretation of every explanation and deliberately address it. |
| **22. Distinguish knowledge states** | Make clear what the decoder knows, what the viewer knows, and what is shown purely for demonstration. |
| **23. Demonstrate equivalence** | When replacing an operation with a shortcut, show both the identical output and the identical resulting state. |
| **24. Honour narrative commitments** | Every introduced mechanism, saved number and promised comparison should eventually receive a payoff. |
| **25. Allow meaningful simultaneous motion** | Coordinated movement can demonstrate a relationship beautifully. Eliminate competing demands on attention. |
| **26. Review the delivered recording independently** | Reassess comprehension after narration generation, since omitted words, pronunciation and timing can invalidate an otherwise excellent script. |

## Where I disagree with Claude's rules

I wouldn't adopt all seventeen literally.

- **One new thing per sentence** can produce unnatural, fragmented speech. A cause and its consequence often belong together.
- **Rigid minimum pauses** can destroy conversational rhythm. The complexity of the material should determine the time afforded.
- **One thing moves at a time** is unnecessarily restrictive for a mathematical animation. Sometimes moving six elements together is precisely how you communicate an invariant.
- **Every chapter is a film of its own** makes excellent production sense, but the assembled film should have narrative continuity and cumulative understanding.

## How I would approach the next review

I'd give independent reviewers the film incrementally, withholding subsequent chapters, technical documentation and the expected answers. At predetermined points, ask them to explain what they believe is happening, predict the next operation and identify anything they're accepting on trust.

The crucial question for each reviewer would be:

**Could you have worked out what happened next from what the film has taught you so far?**

That would catch a substantial class of problems that conventional technical accuracy reviews will happily overlook.

The material itself is genuinely interesting. In particular, I think the progression from recovering a single character, to discovering six identical relationships, to constructing an entire return word could make an exceptionally satisfying mathematical explanation. That's where I'd invest most of the editorial effort.

## 005 Louis

it felt like it got too fast about halfway, i didnt understand the part about "kept" rows (i didnt get what was kept or what we were referring to as their special property). then it seemed to lack pauses as it went on to the real block, a bit disorientating.

(also one other thing, “comma” kept getting spoken with a soft u like “cummer” rather than an o sound like “hover” or “bother” - sounds super inappropriate)

I have given this feedback to claude, i’d like to have some fixes to the script

## 006 ChatGPT

I've read Claude's latest proposed changes and written my own revised version, incorporating your feedback.

- [mibz2\-recording\-script\.md](sandbox:/workspace/scratch/07f84578cafa/mibz2-recording-script.md) — complete script with pauses, animation directions and recording instructions.
- [mibz2\-narration\-voice\.txt](sandbox:/workspace/scratch/07f84578cafa/mibz2-narration-voice.txt) — clean narration ready for voice generation.

## The problem with “kept rows”

I think the missing distinction is between **keeping a character in the output** and **keeping a row as an individual entry in the decoder's lookup table**.

Claude's latest draft still introduces the concept somewhat indirectly. I've rewritten it around a concrete example.

> Remember the list in memory? At the moment, there’s an entry for every row. Each entry tells us what to write and where to go next.
>
> What would a shorter list look like? Let's try a shortcut, starting at row fourteen.
>
> *[Pause 2 seconds]*
>
> Suppose we put the first nine characters together in one entry. That takes us all the way to row two.
>
> *[Pause 3 seconds]*
>
> We'd still look up row fourteen to begin the hop. Then we'd look up row two to start the next one. We could skip the eight lookups in between, because we've already got all their characters.
>
> *[Pause 2.5 seconds]*
>
> A row that still has its own entry in the shorter list is called a kept row. We'll mark those rows in gold.

Only then do we explain **how the decoder chooses which rows to keep**.

I've introduced a comparison using the actual example data:

| | Row 2 | Row 5 |
|---|---|---|
| First character | Space | Space |
| Last character | `,` | `a` |
| Length of run in last column | 2 | 3 |
| Eligible for a ribbon in this example | No | Yes |
| Kept as a separate stop | Yes | No |

This gives the viewer something concrete to reason about.

## The transition to the real block

I've made a more substantial structural change here. I think interrupting the miniature example to introduce Wikidata is intrinsically disorientating, even with longer pauses.

My proposed sequence is:

| Chapter | Subject |
|---|---|
| 7 | Rows that travel together |
| 8 | Which rows do we keep? |
| 9 | The first return |
| 10 | Joining two ribbons |
| 11 | What goes in each entry? |
| 12 | Six hops |
| **13** | **A block from Wikidata** |
| 14 | Where does the time go? |

The viewer finishes the entire miniature demonstration before encountering the larger example. The Wikidata chapter alone contains 18 seconds of deliberate viewing pauses, distributed across the explanation.

## The pronunciation issue

I've removed every spoken occurrence of “comma” and “commas”, including the earlier packing chapter. The punctuation remains visible in the animation.

I've also specified the intended British pronunciation `/ˈkɒmə/`, with the short O of *bother*, should the word be reintroduced.

## One further recommendation

I'd have Claude record **chapters 7–9 in isolation first**. They're the conceptual hinge of the entire film. If the viewer understands those chapters, the subsequent joins have a much better chance of making intuitive sense.

I've verified the example row numbers, characters, destinations and joins against the repository's actual trace. These are proposed script edits, with no changes pushed to Claude's branch or new audio recorded.

## 007 Louis

i cant download that as written

## 008 ChatGPT

I've bundled both files into a single downloadable ZIP.

**[mibz2\-scripts\.zip](sandbox:/workspace/scratch/07f84578cafa/mibz2-scripts.zip)**

If the download link still doesn't work, you can also find it in your [ChatGPT Library](https://chatgpt.com/library).

## 009 Louis

ok so i am gonna post it all to socials (twitter/bluesky)…

📽️🍌 How bzip2 decompression works, and how mibz2 speeds it up https://youtu.be/0XoUkFxZjSo

A visual explainer on the inner workings of the fast decompression library I’ve been working on lately

…can you help me with the per post captioning? also for the first post i think we have a docs page we can link to?

## 010 ChatGPT

Yes! There's a dedicated [film page in the merged PR](https://github.com/lmmx/mibz2/blob/master/docs/site/concepts/film.md), but its deployment was cancelled and the public URL currently returns a 404. I'd link to the [decoder stages documentation](https://lmmx.github.io/mibz2/stages/) for now, which I've verified is live.

I'd post this as a **17-part thread**, attaching the corresponding chapter to each post. Keep the captions conversational, with each giving people a reason to watch the clip rather than summarising everything they're about to see.

I've matched these to the final 20:47 script in the repository. They should work on both Twitter and Bluesky.

---

### 1/17 · Introduction

📽️🍌 How bzip2 decompression works, and how mibz2 speeds it up

https://youtu.be/0XoUkFxZjSo

A visual explainer on the inner workings of the fast decompression library I’ve been working on lately.

Featuring three bananas and a Wikidata dump.

📖 https://lmmx.github.io/mibz2/stages/

🧵 1/17

### 2/17 · Sorting the rotations

One of the most beautiful ideas in data compression is the Burrows–Wheeler transform (BWT).

Imagine writing out every rotation of a string, sorting them alphabetically, then throwing away all but the last column.

With just one extra integer, the whole thing is reversible.

2/17

### 3/17 · Packing the last column

Why go to all that trouble rearranging the letters?

Well, now we have lots of identical letters sitting next to each other, which makes life considerably easier for the compression algorithm.

Enter move-to-front encoding.

3/17

### 4/17 · What comes next?

OK, so we’ve got all the right letters, in entirely the wrong order.

How on earth do we get the original text back?

There’s a lovely little observation about the relationship between the first and last columns of our imaginary square.

4/17

### 5/17 · Finding the right letter

The third A in the first column is the third A in the last column.

This seemingly innocuous fact is enough to reconstruct the entire text, one letter at a time.

This is where the magic of the inverse BWT happens.

5/17

### 6/17 · Why it's slow

Unfortunately, we’ve just constructed something modern CPUs are particularly bad at.

A long chain of dependent memory accesses, where the address of the next thing you need is inside the thing you’re still waiting for.

A classic pointer-chasing problem.

6/17

### 7/17 · Rows that travel together

This is where mibz2 starts doing something interesting.

If you draw out all those memory accesses, a rather conspicuous geometric structure emerges.

Whole groups of neighbouring rows travel together. We can represent each group as a single ribbon.

7/17

### 8/17 · Which rows do we keep?

What if we could skip most of the lookups altogether?

We’d still recover every character, but only some of the rows would need their own entry in the new, much smaller lookup table.

These are the rows we’re going to colour gold.

8/17

### 9/17 · The first return

A little excursion into dynamical systems.

If we start at a gold row and follow the ordinary walk until we next encounter a gold row, the sequence of characters we’ve written is called a first-return word.

What if we could calculate these in advance?

9/17

### 10/17 · Joining two ribbons

Here’s the crux of the algorithm.

By joining two ribbons together, we can construct shortcuts for many different positions in the text simultaneously.

The wider the ribbons, the more work we can save with a single operation.

10/17

### 11/17 · What goes in each entry?

This is called first-return induction.

There’s also a machine-checked proof in Lean that the mathematical model of these joins preserves both the text we write and where we end up.

A particularly satisfying application of formal verification.

11/17

### 12/17 · Six hops

And there we have it 🍌

With 14 preparatory joins, we’ve turned a walk of 33 dependent steps into just 6 hops.

Every character accounted for, right down to the six exclamation marks.

But what does this look like on real data?

12/17

### 13/17 · A block from Wikidata

Here’s a real block from a Wikidata dump.

899,931 steps  
11,215 preparatory joins  
89,874 remaining hops

We’ve eliminated 90% of the steps in the walk.

And we can interleave twelve walks on a single thread to overlap the remaining memory latencies.

13/17

### 14/17 · Where does the time go?

So is decompression now 10× faster?

Sadly, Amdahl’s law would like a word.

When I first introduced this algorithm, it sped up end-to-end Wikidata decompression by 7–11% on eight or more threads.

Here’s where the rest of the time goes.

14/17

### 15/17 · Three ways to call it

There’s another interesting source of parallelism in bzip2.

Individual blocks can be decompressed independently, but first you have to find where they begin and end.

Whether you have a stream or a memory-mapped file makes quite a difference here.

15/17

### 16/17 · Choosing a call

On my 10-core desktop, mibz2 gets through nearly 8 GB/s of decompressed Wikidata JSON with the in-memory reader.

The choice of API matters quite a bit, as does the compressibility of your data.

Here’s a little guide to choosing between them.

16/17

### 17/17 · Fewer steps

And that’s how mibz2 works!

It’s been a rather lovely intersection of combinatorics on words, computer architecture, formal verification and systems programming.

Available for Rust and Python 🦀🐍

https://github.com/lmmx/mibz2

17/17 🍌

---

I'd particularly keep **“Sadly, Amdahl’s law would like a word”** and the callback to the exclamation marks. A little personality goes a long way in a twenty-minute technical explanation.

I'd also resist adding hashtags. The subject matter is distinctive enough, and the thread reads nicely as a personal account of something you've been building.

## 011 Louis

hm so i did the first as

```
mibz2 decompresses bzip2 files, which use the Burrows-Wheeler Transform to compress the source data, hence we need to invert it to get the data back out.

You can consider the data as having been shuffled many times, and when undoing those rearrangements we want to find shortcuts
```

("the promise")

then for the 2nd... this. is not good at all. the video is talking about blocks first off but you are in a completely different approach... im gna have to watch all this again you are writing weirdly about "beautiful" ideas wtf

…

(i said this to claude and it gave some awful response below)

You're right, and I shouldn't have told you to use those. I checked their facts, but not whether each one matched its video. I've rewritten chapters 2 to 17 from what the narrator says in each one, in the same order and in plain words like yours, so **you shouldn't need to rewatch anything**. They all fit both sites.

**One fix to your first post:** the data is only shuffled once. It's the undoing that takes many steps. If you can still change it, I'd make the second paragraph:
```
You can think of the data as having been shuffled. Undoing that takes a lot of small steps, one after another, so we want to find shortcuts
```

**2. Sorting the rotations**
```
bzip2 cuts a file into blocks and packs each one separately. Within a block it shortens long repeats, then sorts every rotation of the text, which puts equal letters side by side in the last column. It only needs to store that column, and the row number of the original text.
```
**3. Packing the last column**
```
The last column is stored as numbers: each letter's place in a list, where a letter moves to the front once it's used. The decoder keeps the same list, so it can turn the numbers back into letters. That gives us all the right letters, but not in the order of the text.
```
**4. What comes next?**
```
To read the text back, find the row with our letter at the end, and the next letter is at the start of that same row. But the decoder only has the first and last columns, and there are 12 As in the last one. Which one is ours?
```
**5. Finding the right letter**
```
Equal letters are in the same order in both columns, so the third A in the first column is the third A in the last. If we turn the table on its side, we can draw a line from each letter to its match. Following those lines gives us the text back in 33 steps.
```
**6. Why it's slow**
```
In memory, those lines are a list with an entry for each row, and each entry says which row to visit next. So the processor can't start the next step until the last one has arrived from memory. What we can do is give it fewer steps.
```
**7. Rows that travel together**
```
Six Ns side by side at the bottom are side by side at the top too, so we can draw their lines as one ribbon. The 12 As land in three groups, so they need three ribbons. Making a ribbon takes work, so in this example we only do it for 3 or more letters.
```
**8. Which rows do we keep?**
```
Instead of an entry for every row, we want a shorter list that skips most of them. If a ribbon comes into a row, we can go straight through it. The other rows keep their own entry, and so does the one we start from. Here that's 6 rows out of 33, marked in gold.
```
**9. The first return**
```
Follow the ordinary walk from one gold row until it reaches a gold row again. The text it writes on the way is called a first-return word. The entry for the first row holds that word and the row to go to next, so here 9 steps become 1 hop.
```
**10. Joining two ribbons**
```
We don't want to do the whole walk just to find those words. Where one ribbon comes into a group of rows and another goes out, we can join the two, and one join here makes six shortcuts. If one ribbon is wider than the other, we split it.
```
**11. What goes in each entry?**
```
Each join keeps the letters from both paths, in order. After 14 joins all 6 entries are ready, and we never had to follow the walk to make them. This is called first-return induction, and there's a proof in Lean that a join never changes what the walk writes.
```
**12. Six hops**
```
Now we can read the text using just the 6 gold rows. At the end we get to the count bzip2 wrote when it shortened the exclamation marks, so we write two more and the original text is back. That took 14 joins in advance, then 6 hops instead of 33 steps.
```
**13. A block from Wikidata**
```
This is a real block from a Wikidata file, with nearly 900,000 rows. About 9 in 10 of them belong to ribbons, so after about 11,000 joins the walk is down to about 90,000 hops. One thread takes turns with 12 walks, so while one waits for memory the others can move.
```
**14. Where does the time go?**
```
A tenth of the steps doesn't make it ten times faster. The data still has to be unpacked and checked, and preparing the shortcuts took a little longer than using them. When mibz2 first used this method, it decoded this file 7 to 11% faster on 8 or more threads.
```
**15. Three ways to call it**
```
A large file has many blocks, and threads can share them once they know where each one starts. With a stream, one thread has to read through all the blocks in order to find out. If the whole compressed file is in memory, all the threads can search for them at once.
```
**16. Choosing a call**
```
Which call to use:

- BzReader::parallel if your file arrives as a stream
- BzReader::parallel_in_memory if the whole file is already in memory
- decode_parallel if it's in memory and you need the whole text at once

Speeds depend on your data, so do measure with your own files.
```
**17. Fewer steps**
```
Back to the first nine letters. The ordinary walk took 9 steps to write them, and with the shorter list it's 1 hop to exactly the same place. So where there are long runs of letters, we make fewer trips to memory to find out what comes next.

https://github.com/lmmx/mibz2
```

The repo copy still has ChatGPT's wording. Once you've posted, tell me about any edits you made and I'll update it to match.

…no you just put the transcript in here wtf that is pure slop. the tweet text is a chance to put things in our own words and be approachable not take this soap box lecturer tone.

I would start the 2nd one by talking about blocks and say something simple jeez



## 012 ChatGPT

I'd go with something like this for **2. Sorting the rotations**

```text
bzip2 splits larger files into blocks and compresses each one separately.

For the sake of illustration we’re going to use a very small block containing just “a banana, a banana, a banana!!!!!!” so we can fit all of its rotations on screen at once
```

The caption gives people some context for what they're about to watch. The animation can do the explaining.

## 013 Louis

no so i used this for chapter 2 

bzip2 splits files into blocks it compresses separately

Illustrated here with a tiny block for the phrase “a banana, a banana, a banana!!!!!!” (so all its rotations fit on screen)

✍️ For a more detailed run through of BWT Last-First data structures, see: https://lmmx.github.io/mibz2/blog/2026-11-02-revisiting-space-time-tradeoff-bwt-inversion/#1-from-sorted-rotations-to-the-transformation-vector 

## 014 ChatGPT

**3. Packing the last column**

```text
There are 6 n’s in our example, none of which were adjacent in the original text

Having applied the BWT they’re now all next to each other, so once we’ve encoded the first n we just need to say how many more there are

✍️ https://lmmx.github.io/mibz2/stages/mtf-and-runs/
```

## 015 Louis

hm so i think i would be helped to write this if i could fire some simple questions and answer them: like where exactly is the MTF used? what are we describing here

## 016 ChatGPT

Yes, let's work through it conversationally.

**Where exactly is move-to-front (MTF) used?**

After the Burrows–Wheeler transform, before Huffman coding.

The compression pipeline is roughly:

1. Run-length encoding of the original data
2. Burrows–Wheeler transform
3. **Move-to-front encoding**
4. Run-length encoding of the resulting zeroes
5. Huffman coding

**What does MTF actually do?**

It replaces each character with its position in a continually rearranged list of characters. Whenever you use a character, you move it to the front of the list.

**Why bother doing that?**

Because a character you've just used is now at position zero.

So in our banana example, the six consecutive `n`s in the BWT's last column become:

```text
n n n n n n
6 0 0 0 0 0
```

We can now encode that run of five zeroes very cheaply.

**What's particularly useful about that?**

Every repeated character produces zeroes, regardless of which character it is. MTF gives us a uniform way of representing repetition.

**So what are we actually watching in chapter 3?**

We're watching the decoder reverse this process, reconstructing the last column of the BWT from the compressed data.

We haven't started inverting the BWT yet. That's chapter 4 onwards.

I think the interesting point for your caption is that **the BWT creates the conditions that make MTF effective.** The two techniques work together.

## 017 Louis

i said to claude: chatgpt said:

Yes, let’s work through it conversationally.

Where exactly is move-to-front (MTF) used?

After the Burrows–Wheeler transform, before Huffman coding.

The compression pipeline is roughly:

1. Run-length encoding of the original data
2. Burrows–Wheeler transform
3. Move-to-front encoding
4. Run-length encoding of the resulting zeroes
5. Huffman coding

What does MTF actually do?

It replaces each character with its position in a continually rearranged list of characters. Whenever you use a character, you move it to the front of the list.

Why bother doing that?

Because a character you’ve just used is now at position zero.

So in our banana example, the six consecutive ns in the BWT’s last column become:

n n n n n n
6 0 0 0 0 0

We can now encode that run of five zeroes very cheaply.

What’s particularly useful about that?

Every repeated character produces zeroes, regardless of which character it is. MTF gives us a uniform way of representing repetition.

So what are we actually watching in chapter 3?

We’re watching the decoder reverse this process, reconstructing the last column of the BWT from the compressed data.

We haven’t started inverting the BWT yet. That’s chapter 4 onwards.

I think the interesting point for your caption is that the BWT creates the conditions that make MTF effective. The two techniques work together.

...my confusion here is kind of whether my caption is useful to understand where this sits overall: at a guess i would say that we are doing this to reconstruct the last column of the BWT but i am kind of lost (this is all being done backwards?)

…and claude said:

You guessed right, on both counts. Chapter 3 rebuilds the BWT's last column, and it's all being done backwards. The confusing part is that **the direction flips between chapters 2 and 3**, and your caption only describes the compressing side.

**Compressing (chapter 2 shows the first two steps)**
1. Shorten long repeats (six `!` become four and a count)
2. BWT: sort the rotations, and keep the last column
3. Move-to-front: turn that column's letters into numbers
4. Huffman coding: pack the numbers into bits

**Decompressing (the rest of the film)**
1. Undo the Huffman coding, to get the numbers
2. **Undo move-to-front, to get the last column: chapter 3**
3. Undo the BWT, to get the letters back in order: chapters 4 to 12
4. Put the long repeats back: the end of chapter 12

So chapter 3 is quick preparation, and chapter 4 is where the hard part starts. ChatGPT's explanation is right too, including the `6 0 0 0 0 0` for the six Ns, which I checked against our example.

I'd have the caption say where we are first, then mention the list:

```
Now we go backwards to decompress it. First we need the BWT’s last column back

bzip2 stored it using a “Move To Front” list, which turns repeats into small numbers. The decoder keeps the same list to undo that

✍️ MTF docs: https://lmmx.github.io/mibz2/stages/mtf-and-runs/
```

That fits both sites. It also sets up chapter 4, which can start from "we've got the last column, now how do we get the text out of it?"

## 018 ChatGPT

I think the missing piece of context is **what happens to the last column between chapters 2 and 3**.

At the end of chapter 2, we've established that the last column and the original row number are sufficient to reconstruct the original text.

But we haven't explained how that last column actually gets stored in a `.bz2` file.

That's what chapter 3 is about. It introduces the encoding technique, then illustrates its reversal.

| | Input | Output |
|---|---|---|
| MTF encoding | Characters | Positions in a list |
| MTF decoding | Positions in a list | Characters |

Interestingly, **both the encoder and decoder perform the same move-to-front operation**. They maintain identical lists without having to transmit the changing list itself.

I'd therefore write something like:

```text
So how does bzip2 actually store the last column of the BWT?

One of the steps is Move-To-Front (MTF) encoding, which replaces characters with their positions in a list

Here we’re doing the reverse to recover the last column

✍️ https://lmmx.github.io/mibz2/stages/mtf-and-runs/
```

That first question provides the continuity with your previous post that I think was missing.

## 019 Louis

hmm it is a bit sparse, it is missing something. read the transcript for this chapter and think what would be helpful to add info wise

## 020 ChatGPT

I've reread the [chapter 3 transcript](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/SCRIPT.md#3-packing-the-last-column-22717-to-34163).

I think what's missing is **why we want to represent characters as positions in a list in the first place**. After all, characters are already represented by numbers internally, so what have we gained?

The useful distinction is that MTF assigns characters **dynamic numerical values based on how recently they were used**.

This has two desirable properties:

- Recently encountered characters are represented by small numbers.
- Consecutive repetitions of any character are represented by zeroes, which can then be run-length encoded.

And the BWT has conveniently arranged our data to exhibit both of these properties.

I'd try something like:

```text
The BWT tends to bring identical characters together

We can exploit this by encoding characters according to how recently we’ve seen them, using a Move-To-Front (MTF) list

Here we’re reversing this process to recover the last column

✍️ https://lmmx.github.io/mibz2/stages/mtf-and-runs/
```

Or, slightly more implementation-oriented:

```text
To encode the last column of the BWT we maintain a list of characters ordered by most recent use (Move-To-Front)

This has the convenient property that consecutive repeats of any character are encoded as zeroes, which we can then run-length encode
```

I particularly like the **recency** angle because it explains the motivation behind the data structure, while the animation demonstrates the mechanics.

## 021 Louis

wait... my caption doesnt say what we are MTF encoding... is it the last column?

```
The BWT tends to bring identical chars together. We exploit this by encoding chars according to how recently we’ve seen them, using a “Move-To-Front” list.

Consecutive repeats of any character are encoded as zeroes, which we can then run-length encode

✍️ https://lmmx.github.io/mibz2/stages/mtf-and-runs/
```

## 022 ChatGPT

Yes, **it's the last column of the sorted rotations** that we MTF encode. The original row number is stored separately in the block header.

I'd make a small adjustment to yours:

```text
The BWT tends to bring identical chars together in the last column. We encode this column using a Move-To-Front list, ordered by most recent use.

Consecutive repeats of any character are encoded as zeroes, which we can then run-length encode

✍️ https://lmmx.github.io/mibz2/stages/mtf-and-runs/
```

That also makes the relationship between BWT and MTF explicit.

## 023 Louis

what shall i do for the rest of the captions? give your suggested continuation of the chapters 4-17

## 024 ChatGPT

I'd carry on in the style of your first three posts, using the captions to explain **why we're interested in what's being illustrated**, leaving the animation to demonstrate how it works.

I've gone through the final transcript and the accompanying technical docs. I've also picked out some additional details from the docs that aren't in the narration.

### 4. What comes next?

```text
We’ve now recovered the last column of the BWT, and we can get the first column simply by sorting a copy of it

Since each row is a rotation of our original text, its last char immediately precedes its first

We can use this to work out which chars follow which
```

### 5. Finding the right letter

```text
There are 12 a’s in our text. How do we know which is which?

The rotations starting with ‘a’ are sorted by what comes after it. Moving the ‘a’ to the end leaves them in the same relative order

So we can match the 3rd ‘a’ in one column to the 3rd in the other, etc.
```

### 6. Why it's slow

```text
To read the first few chars of “a banana” we visit rows 14, 5, 26, 23, 32…

The awkward thing for the CPU is that it only finds out it needs row 26 when it gets row 5 back from memory

✍️ On memory-level parallelism: https://lmmx.github.io/mibz2/concepts/couriers/
```

### 7. Rows that travel together

```text
The runs of identical chars that made the last column easy to compress are useful a second time, when we come to invert the BWT

Each run maps to consecutive positions in the first column, so we can represent a whole group of lookups as one ‘ribbon’
```

### 8. Which rows do we keep?

```text
Suppose we could look up “a banana,” in one go

We’d still need to know where to go to get the next char, but we could do away with 8 intermediate lookups

Here’s how we choose which rows get to keep an entry in our lookup table (shown in gold)
```

### 9. The first return

```text
A ‘first return’ here means getting back to any of the gold rows, so we can start at row 14 and make our first return at row 2

The chars we pick up along the way form a ‘first-return word’

Our first one is “a banana,” and the second is just a space
```

### 10. Joining two ribbons

```text
Of course if we had to do all 9 lookups to work out what to put in the shortcut we wouldn’t have saved ourselves much

There are 2 occurrences of ‘an’ in each banana. Here’s how we find all 6 in one go, before we’ve decoded a single banana
```

### 11. What goes in each entry?

```text
This is called first-return induction

Each join has to preserve both the sequence of bytes we write and the position we end up in

There’s a formal proof of this in Lean for the mathematical model

✍️ https://lmmx.github.io/mibz2/stages/induction/
```

### 12. Six hops

```text
If you’ve been wondering why it takes 33 steps to recover a 34 character string, it’s the 6 exclamation marks at the end

Before the BWT, bzip2 shortened those to 4 exclamation marks and a count of 2. The last of our 6 hops gives us that count back
```

### 13. A block from Wikidata

```text
I used runs of 3 or more chars to illustrate this with the bananas. In practice mibz2 uses a threshold of 17

In this block of Wikidata only 6.7% of runs are that long, but they account for 90% of the rows

899,931 steps → 89,874 hops
```

### 14. Where does the time go?

```text
How much faster does that actually make decompression?

When I introduced first-return induction in mibz2 v0.5.7, Wikidata decompression got 7–11% faster on 8 or more threads

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/
```

### 15. Three ways to call it

```text
Back to the blocks we started with. We can decompress them independently, so in principle we can give each CPU core a different block

One slight complication is that a bzip2 block header doesn’t tell you how long the block is
```

### 16. Choosing a call

```text
Even if you have the entire .bz2 file in memory you might not want the entire decompressed file in memory too (in the case of this Wikidata dump it’s about 18× the size)

✍️ https://lmmx.github.io/mibz2/getting-started/which-api/
```

### 17. Fewer steps

```text
And that’s how we get our bananas back 🍌

If you’ve got some large .bz2 files lying around I’d be interested to hear how mibz2 gets on with them

Available for Rust & Python
https://github.com/lmmx/mibz2

Full video
https://youtu.be/0XoUkFxZjSo
```

---

I particularly like **7, 10, 12 and 13** as captions because they make connections across chapters that someone watching the individual clips might otherwise miss. The 6.7% statistic in particular gives some intuition for why the method works so well on Wikidata.

I've kept each under 280 characters, including the raw URLs.

## 025 Louis

is this accurate?

We’ve now recovered the last column of the BWT, and it turns out we can get the first column simply by sorting a copy of the last.

Since each row is a rotation of our original text, its last char immediately precedes its first. This is what we end up ‘walking’ step by step to reconstruct

## 026 ChatGPT

Yes, with two small technical nuances:

- The last character precedes the first **cyclically**, since rotations wrap around.
- What we actually walk is the mapping between corresponding occurrences of characters in the two columns.

I'd write:

```text
We’ve now recovered the last column of the BWT, and sorting a copy gives us the first

Since each row is a rotation of our original text, its last char immediately precedes its first (with wraparound)

Matching up the two columns lets us ‘walk’ the text in its original order
```

That also sets up chapter 5, which explains how we actually perform that matching.

## 027 Louis

is this a good caption then?

We’ve now recovered the last column of the BWT: sorting a copy of it will give us the first!

Since each row is a rotation of our source text, its last char immediately precedes its first (it wraps around)

Matching up the two columns lets us ‘walk’ the text in its original order

## 028 ChatGPT

Yes, I think this works well. It explains what we've recovered, why the relationship between the columns matters, and what we're going to do with it.

I'd make just one technical refinement: **“our source text” → “our block”**, since the initial run-length encoding has already taken place.

Otherwise I'd keep it as you've written it. The “it wraps around” parenthetical is particularly helpful, and the final sentence sets up chapter 5 naturally.

## 029 Louis

ok so for chapter 5 how do i explain why the third a in the first column corresponds to the third a in the last? is this what’s called the LF mapping?

## 030 ChatGPT

Yes! This is the property underlying the **Last–First (LF) mapping**.

The reason is that all the rotations beginning with `a` have the same first character, so their relative alphabetical order is determined entirely by what follows it.

Imagine three such rows:

```text
abac
acab
adab
```

Move the initial `a` to the end of each:

```text
baca
caba
daba
```

Their relative order hasn't changed. The same characters are still determining their alphabetical order.

Hence the *nth* occurrence of any character in the first column corresponds to its *nth* occurrence in the last.

Strictly speaking, LF maps from the last column to the first. The forward walk in your video uses its inverse, often denoted Ψ (Psi).

**Suggested caption:**

```text
How do we know which of the 12 a’s is which?

All the rotations starting with ‘a’ are sorted by what follows it. Moving that ‘a’ to the end of each rotation preserves their relative order

This is the basis of the Last-First (LF) mapping
```

## 031 Louis

no no this is a bad caption because it needs to work without reference to the video (you refer to “the 12 A’s” which the reader who hasn’t seen the video has no reference to

## 032 ChatGPT

```text
In the BWT, the nth occurrence of a char in the last column corresponds to its nth occurrence in the first (Last-First mapping)

This is because rotations starting with the same char are sorted by what follows it, so moving it to the end preserves their relative order
```

That gives someone reading the post in isolation both the property and the reasoning behind it.

## 033 Louis

Wait. I think there's potentially a misunderstanding going to take place because someone will be like, "What do you mean repeated runs are the same? Like 1A is the same as the next, and we're talking about repeats, so they're all the same. So what do you mean that one is the same as the other?" Obviously, we are talking about we slightly overcompressed the idea here. We're meant to be talking about like the relative position of the row that they come from in the source rotation or something,

## 034 ChatGPT

Exactly. The important distinction is between **the character itself and its occurrence at a particular position in the original text**.

We're trying to establish which rows are rotations of one another by exactly one position. The fact that identical characters preserve their relative order allows us to identify those rows unambiguously in our example.

I think framing this in terms of **rows** makes it much clearer:

```text
Consider all the rows in the BWT matrix ending in ‘a’

Moving that ‘a’ to the front of each row preserves their relative order, since the same chars still determine their alphabetical ordering

Hence the 3rd row ending in ‘a’ becomes the 3rd row starting with ‘a’
```

Or with the terminology included:

```text
In the BWT matrix, rotating the 3rd row ending in ‘a’ one place to the right gives us the 3rd row starting with ‘a’ (Last-First mapping)

Moving a common suffix to the front of each row preserves their relative alphabetical order
```

I'd favour the second. It makes explicit what the mapping actually maps, which is **row indices**.

## 035 Louis

are we repeating the last post?

ch4: We’ve now recovered the last column of the BWT: sorting a copy of it will give us the first!

Since each row is a rotation of our block text, its last char immediately precedes its first (it wraps around). Matching up the two columns lets us ‘walk’ the text in its original order


ch5: In the BWT matrix, rotating the 3rd row ending in ‘a’ one place to the right gives us the 3rd row starting with ‘a’ (Last-First mapping)

Moving a common suffix to the front of each row preserves their relative alphabetical order

## 036 ChatGPT

No, they're complementary.

- **Chapter 4** establishes why matching the two columns lets us reconstruct the text.
- **Chapter 5** establishes how we can actually perform that matching despite repeated characters.

I'd make that progression more explicit by opening chapter 5 with the problem:

```text
How do we match up the two columns of the BWT when the same char occurs multiple times?

Moving the final ‘a’ to the front of all rows ending in ‘a’ preserves their relative alphabetical order

Hence the 3rd row ending in ‘a’ maps to the 3rd starting with ‘a’ (LF mapping)
```

That picks up directly where your previous caption left off, while still working independently.

## 037 Louis

ok so for chapter 6 how do i explain why this is slow? i think it would be useful to introduce the term pointer chasing here

## 038 ChatGPT

Yes, **pointer chasing** is exactly the term I'd introduce here.

The important distinction is that CPUs can normally hide some of the latency of accessing memory by having multiple reads in flight simultaneously. Here, each read depends on the result of the previous one, preventing that parallelism.

I'd write:

```text
The conventional approach to inverting the BWT involves a lot of pointer chasing

CPUs can have multiple memory requests in flight simultaneously, but here we don’t even know the address of the next lookup until the previous one comes back
```

Or, slightly more explicitly for programmers:

```text
Inverting the BWT involves repeatedly doing something like i = next[i]

This is known as pointer chasing. Each lookup depends on the result of the previous one, so we can’t overlap the memory accesses to hide their latency
```

I prefer the second. `i = next[i]` communicates the entire problem remarkably economically, and sets up the motivation for mibz2's shortcuts.

## 039 Louis

ok so for chapter 7 how do i explain what the ribbons actually represent and how they help with the pointer chasing problem?

## 040 ChatGPT

The useful thing to understand is that **a ribbon represents a group of pointers that all have the same relative offset**.

For example, in your banana block:

| Row | Next row | Offset |
|---:|---:|---:|
| 27 | 15 | −12 |
| 28 | 16 | −12 |
| 29 | 17 | −12 |
| 30 | 18 | −12 |
| 31 | 19 | −12 |
| 32 | 20 | −12 |

This arises from the order-preserving property of the LF mapping we introduced in chapter 5.

We can therefore describe all six pointers with a single operation. The benefit for pointer chasing comes when we **compose** these operations, allowing us to calculate shortcuts for multiple paths simultaneously.

For the caption I'd write:

```text
It turns out that runs of identical chars in the last column of the BWT give rise to groups of pointers with identical offsets

We can treat each group as a single entity (illustrated here as a ribbon), allowing us to compute many shortcuts at once
```

I'd leave the mechanics of joining ribbons for chapter 10. The important observation here is that there's exploitable structure in what initially appeared to be fairly arbitrary memory accesses.

## 041 Louis

but i never called them a ribbon in my own code and dont want to start now... can we use the proper term?

## 042 ChatGPT

Yes. I checked [`src/open.rs`](https://github.com/lmmx/mibz2/blob/master/src/open.rs), and the terminology you use is **LF strips**. The corresponding Rust struct is `Strip`.

You distinguish between:

- **Thin runs** — short runs whose rows are retained.
- **Thick strips** — long runs whose rows are eliminated through first-return induction.

For chapter 7 I'd write:

```text
Runs of identical chars in the last column of the BWT map to consecutive rows in the first column, all with the same relative offset

mibz2 exploits this by representing long runs as LF strips, allowing us to compute shortcuts for many rows at once
```

Or with the accompanying documentation:

```text
Within a run of identical chars in the last column of the BWT, the LF mapping is simply a constant offset

We can exploit this by treating entire runs as single units (LF strips) when computing shortcuts

✍️ https://lmmx.github.io/mibz2/stages/pass-1/
```

I prefer the second. It makes the mathematical property we're exploiting particularly clear.

## 043 Louis

ok so for chapter 8 how do i explain which rows we keep and why? i think it would be useful to introduce the distinction between thin and thick runs here

## 044 ChatGPT

The distinction worth making is that **the cost of a join is largely independent of the width of the strip**. So the longer the run, the more rows benefit from the same amount of work.

For short runs, the cost of constructing the shortcuts can outweigh the savings in pointer chasing.

I'd write:

```text
We distinguish between ‘thin’ and ‘thick’ runs in the last column of the BWT

The longer the run, the more rows benefit from a single join

So we compute shortcuts through thick runs and retain individual lookup table entries for thin runs (and the starting row)
```

I'd save the actual threshold of 17 for chapter 13, where you introduce the real Wikidata block.

## 045 Louis

claude’s seems to be better than yours for a change…

Yes, thin and thick is the right way in, because it answers "which rows?" and "why?" together. We keep the rows in **thin** runs, because shortcuts are only worth making through **thick** ones. A join costs about the same whether it covers 6 rows or 6,000, so a thick run pays for itself and a thin one doesn't.

```
We call runs of 17+ identical chars “thick”, and shorter ones “thin”

Making shortcuts through a run takes about the same work however wide it is, so it only pays off for the thick ones

We keep the rows in the thin runs, and use shortcuts to jump from one kept row to the next
```

It's 277 characters, so it fits both sites.

- **The cutoff is different in the video:** 17+ is what your code uses, but the banana example counts 3 or more as thick, or it would have no thick runs at all. The video says so on screen, so I left it out of the caption.
- **One small exception:** the row where the text starts is always kept, even if it's in a thick run. It isn't worth space in the post, but it's there if anyone asks.

This also sets up chapter 9, since the text written between one kept row and the next is the first-return word.

## 046 ChatGPT

I prefer Claude’s framing too, particularly the final sentence. It introduces the idea of **jumping between retained rows**, which gives the reader a reason to understand what a kept row is before chapter 9.

I'd just make the cost argument a little more precise. It's the individual join whose cost is largely independent of width, rather than the entire process of constructing shortcuts through a run.

```text
We call long runs of identical chars in the BWT “thick” and shorter ones “thin”

A join costs roughly the same regardless of how many rows benefit, so it only pays off for thick runs

We keep the rows in thin runs and use shortcuts to jump from one kept row to the next
```

I'd still leave the numerical threshold for chapter 13. Introducing 17 while the viewer is watching runs of 3 being treated as thick risks unnecessary confusion.

## 047 Louis

can you tell me anything about my code here ? that was useful before to help ground our writing

## 048 ChatGPT

Yes, having looked at your actual implementation in [`src/open.rs`](https://github.com/lmmx/mibz2/blob/master/src/open.rs), there are some interesting details that help explain the distinction.

### 1. Thin and thick runs get fundamentally different representations

Your code explicitly defines:

```rust
pub(crate) const LIMIT: u32 = 16;
```

| | Thin run | Thick run |
|---|---|---|
| Length | 1–16 | 17+ |
| Representation | Individual retained row ranks | A single LF strip, except where split around the starting row |
| Treatment | Retained | Eliminated through induction |

Your `Strip` struct is particularly illustrative:

```rust
struct Strip {
    from: u32,
    to: u32,
    width: u32,
    byte: u8,
}
```

So you can describe the mapping of thousands of rows with just four fields. That's the property we introduced in chapter 7 being put to practical use.

### 2. What exactly are we keeping?

You're effectively constructing a **smaller lookup table for the inverse BWT**.

The conventional table has an entry for every row. Your new table only needs entries for the retained rows, each of which ultimately tells us:

- Which retained row to visit next.
- What sequence of bytes to output on the way there.

The eliminated rows' contributions are incorporated into those sequences.

### 3. Why is this worthwhile?

I checked the [actual Wikidata fixture](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/fixtures/block.json) used in your film.

| | Runs | Rows |
|---|---:|---:|
| Thin | 47,736 | 89,874 |
| Thick | 3,448 | 810,057 |

What's particularly interesting here is that **you retain 93% of the runs but only 10% of the rows**.

That's why distinguishing between the two is so effective. A relatively small number of thick runs account for the vast majority of the pointer chasing.

### 4. A nice implementation detail

On your AVX2 path, the maximum thin run of 16 rows fits exactly into one 256-bit vector of 16-bit row ranks. You exploit this to write all 16 ranks in a single store, advancing the write position by the actual run length.

You've written about this in [Sixteen at a stroke](https://lmmx.github.io/mibz2/blog/2026-11-21-sixteen-at-a-stroke/).

### Suggested chapter 8 caption

With that context, I'd lean towards explaining what we're actually constructing:

```text
We’d like to build a smaller lookup table for the inverse BWT

We distinguish between short (“thin”) and long (“thick”) runs of identical chars

We retain individual entries for rows in thin runs, and compute shortcuts through thick runs to reduce pointer chasing
```

I think **“a smaller lookup table for the inverse BWT”** is the missing piece of context in our earlier attempts. It gives the reader a concrete data structure to associate with the otherwise rather abstract notion of keeping rows.

## 049 Louis

ok so for chapter 9 how do i explain what a first-return word is and how it relates to what we actually store in the smaller lookup table? can you ground it in my code again

## 050 ChatGPT

Yes, and there's a particularly useful implementation detail here. **Your smaller lookup table can still use just 4 bytes per entry, even though a single entry can represent an entire sequence of characters.**

### What is a first-return word?

Imagine following the ordinary BWT walk, starting at a retained row, until you next encounter *any* retained row.

There are two things we're interested in:

- **The first-return map** tells us which retained row we arrive at.
- **The first-return word** tells us which bytes we would have written along the way.

I checked your [banana example fixture](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/fixtures/mini.json), and these are the actual six entries, in traversal order.

| Starting row | First-return word | Next retained row |
|---:|---|---:|
| 14 | `a banana,` | 2 |
| 2 | A single space | 13 |
| 13 | `a banana,` | 1 |
| 1 | A single space | 12 |
| 12 | `a banana!!!!` | 0 |
| 0 | Count byte `0x02` | 14 |

Notice that rows 14 and 13 have **identical return words but different destinations**.

### What does your Rust code actually store?

In [`src/open.rs`](https://github.com/lmmx/mibz2/blob/master/src/open.rs), your `Kernel` contains these fields, amongst others:

```rust
edges: Vec<u32>,
spelling: Vec<u8>,
inline16: Vec<[u8; INLINE]>,
lens: Vec<u8>,
```

On the packed forward path, each entry in `edges` encodes two things within a single `u32`:

- **Lower bits:** the index of the next retained row.
- **Upper bits:** a dictionary code identifying the first-return word.

You can see this particularly clearly in your `emit()` function. Simplifying away the fallback paths:

```rust
let edge = edges[j as usize];
let code = edge >> bits;
j = edge & mask;
```

The words themselves are stored separately, with words of up to 16 bytes accommodated in fixed-width slots and longer words held in a separate byte buffer.

This means the pointer chasing can operate over a very compact table, independently of the length of the words being recovered.

You've documented these two operations separately under [Wiring](https://lmmx.github.io/mibz2/stages/wiring/) and [Spelling](https://lmmx.github.io/mibz2/stages/spelling/).

### Suggested chapter 9 caption

```text
The sequence of bytes we’d normally write when walking from one retained row to the next is called a “first-return word”

mibz2 can pack both the index of the next retained row and a dictionary code for the corresponding word into a single 32-bit integer
```

I particularly like including the 32-bit detail here. It adds something genuinely interesting that the animation doesn't explain, and gives programmers a concrete understanding of how the shortcuts are represented in memory.

## 051 Louis

ok so i have The sequence of bytes we’d normally write when walking from one retained row to the next is called a “first-return word”

mibz2 can pack both the index of the next retained row and a dictionary code for the corresponding word into a single 32-bit integer
vs.
A “first-return word” is the text we write on the way from one kept row to the next

In the smaller table, each kept row stores where to go next and a code for its word. The words go in a dictionary, since lots of rows share the same one

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/ 

## 052 ChatGPT

I'd go with the first, with the link from the second. The 32-bit detail is genuinely interesting, and “can pack” is technically accurate given your implementation has fallback representations.

```text
A “first-return word” is the sequence of bytes we’d write walking from one retained row to the next

mibz2 can pack the next row’s index and a dictionary code for that word into a single 32-bit integer

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/
```

The dictionary sharing is interesting too, but I'd save that for chapter 11, where you're discussing the construction of the entries themselves.

## 053 Louis

how about A “first-return word” is the sequence of bytes we’d write walking from one retained row to the next

mibz2 can pack the next retained row’s index and a dictionary code for the word into one 32-bit integer, so each hop writes a whole word

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/ 

## 054 ChatGPT

I like it. The only slight issue is that “so each hop writes a whole word” implies that packing the entry into 32 bits is what enables this. Your implementation also separates the pointer chasing from the actual writing of the words.

I'd phrase it as:

```text
A “first-return word” is the sequence of bytes we’d write walking from one retained row to the next

Each hop now gives us a whole word. mibz2 can pack the next retained row’s index and a dictionary code for the word into 32 bits

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/
```

That preserves both the conceptual benefit and the implementation detail.

## 055 Louis

Okay, so I don't want to overdo it, but when I read this, I don't immediately understand what it is talking about when it says return or why it's the first. Like it's quite obscure to me. I'm trying to avoid this kind of confusion in the reader

## 056 ChatGPT

I think the missing intuition is that **we're returning to a set of rows**, rather than returning to where we started. And it's the *first* return because we stop as soon as we encounter any member of that set again.

I'd prioritise explaining that over the 32-bit implementation detail here.

```text
Starting at a retained row, we follow the usual BWT walk until we first encounter another retained row

This is our “first return” to the set of retained rows

The sequence of bytes we’ve written along the way is called a “first-return word”
```

You could then introduce the dictionary and 32-bit representation in chapter 11, **What goes in each entry?**, where they're particularly relevant.

That also gives chapter 9 a single, well-defined purpose.

## 057 Louis

No, you've overdone it. Also, you've completely removed my original, like, link and stuff. You've really hammed that up

## 058 ChatGPT

I'd just tweak the definition and keep the rest of yours:

```text
Starting at a retained row, the bytes we write until we first reach a retained row again form a “first-return word”

mibz2 can pack the next retained row’s index and a dictionary code for the word into a single 32-bit integer

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/
```

## 059 Louis

That's fine, however I think you've left it implied that the reason we want to pack it into the integer is that we, like, improve cache retention

## 060 ChatGPT

I'd make that benefit explicit, yes. More entries fit in each cache line, reducing pressure on the CPU cache.

```text
Starting at a retained row, the bytes we write until we first reach one again form a “first-return word”

mibz2 can pack the next row’s index and a dictionary code for the word into 32 bits so more entries fit in cache

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/
```

## 061 Louis

Okay, and is first return word like something to do with Bzip2? Is it to do with like Rauzy-Veech induction? Is it something that's only used in mibz2 itself or what? Like you can't just drop quotes on something like that and like expect a reader to just accept it

## 062 ChatGPT

**It comes from symbolic dynamics and combinatorics on words.** It's established mathematical terminology, independent of bzip2 and mibz2.

There are three related concepts here:

- **First-return maps** come from dynamical systems. They describe where a trajectory first returns to a chosen subset.
- **Return words** describe the sequence of symbols encountered during that journey.
- **Rauzy–Veech induction** is a particular application of first-return maps to interval exchange transformations. ([www-igm.univ-mlv.fr](https://www-igm.univ-mlv.fr/~perrin/Recherche/Publications/Articles/ita170002.pdf?utm_source=chatgpt.com#page=1), [labri.fr](https://www.labri.fr/perso/vdelecro/Salta2015-notes.pdf?utm_source=chatgpt.com#page=15), [www-igm.univ-mlv.fr](https://www-igm.univ-mlv.fr/~perrin/Recherche/Publications/Articles/ita170002.pdf?utm_source=chatgpt.com#page=2))

Interestingly, your own [Lean formalisation](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/FirstReturn.lean) defines first-return maps and return words for arbitrary finite permutations, independently of BWT or Rauzy–Veech induction.

What's particular to mibz2 is how you're applying this mathematics to accelerate decompression.

**I'd explicitly introduce the mathematical connection in the caption.** It gives readers some intellectual context for the terminology.

```text
Borrowing from symbolic dynamics, we call the bytes written between successive visits to retained BWT rows a first-return word

mibz2 can pack its dictionary code and the next row’s index into 32 bits so more entries fit in cache

✍️ https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/
```

I'd introduce Rauzy–Veech induction in chapter 10 or 11, when you're actually showing how those return words are constructed.

## 063 Louis

ok so for chapter 10 how do i explain what joining two LF strips actually does? is this where we introduce Rauzy-Veech induction? can you ground it in my code again

## 064 ChatGPT

Yes, **chapter 10 is exactly where I'd introduce Rauzy–Veech induction**. Chapter 9 established what we want to calculate (first-return words), and chapter 10 explains how we calculate them efficiently.

### What does joining two LF strips actually do?

Remember that an LF strip represents a group of rows with the same displacement.

Joining two strips effectively **composes their mappings and concatenates their words**.

I checked the actual [banana example fixture](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/fixtures/mini.json). The first join in the animation does the following, in the forward direction of the walk:

| Starting row | First step (`a`) | Second step (`n`) |
|---:|---:|---:|
| 18 | 27 | 15 |
| 19 | 28 | 16 |
| 20 | 29 | 17 |
| 21 | 30 | 18 |
| 22 | 31 | 19 |
| 23 | 32 | 20 |

The first strip adds 9 to each row index. The second subtracts 12.

We can therefore replace both with a single strip that subtracts 3 and writes `an`.

**We've just calculated six shortcuts with one operation.** We haven't had to chase any of those six paths individually.

### How your code implements this

In [`src/open/endpoint/out_scratch_flat.rs`](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint/out_scratch_flat.rs#L1706-L1763), the general elimination loop contains these lines:

```rust
let w = aw.min(bw);
left -= w;
taken += 1;
```

Here `aw` and `bw` are the widths of the two strips being joined.

- `left` decreases by the number of rows eliminated.
- `taken` increases by **one**, regardless of how many rows were eliminated.

Then the corresponding return words are concatenated:

```rust
let word = self.tape.put(self.word(x), self.word(y));
```

If one strip is wider than the other, the remaining portion is preserved for a subsequent join.

This also explains something particularly useful about the animation:

| Join | Incoming word | Outgoing word | Combined word | Rows covered |
|---|---|---|---|---:|
| 1 | `a` | `n` | `an` | 6 |
| 2 | `␠` | `b` | `␠b` | 3 |
| 3 | `␠b` | `an` | `␠ban` | 3 |

The third join is where you see the wider strip being split.

### Where Rauzy–Veech induction comes in

Mathematically, you're treating the BWT permutation as a **discrete interval exchange transformation**.

Rauzy–Veech induction constructs a first-return map on a smaller interval by comparing the two rightmost intervals and removing the shorter length. ([w3.impa.br](https://w3.impa.br/~viana/out/ietf.pdf?utm_source=chatgpt.com#page=17))

Your implementation adapts this to integer-width strips, with additional handling for equal widths and self-closing intervals. Classical Rauzy–Veech induction excludes the equal-width case, which is actually the very first join in your animation. ([w3.impa.br](https://w3.impa.br/~viana/out/ietf.pdf?utm_source=chatgpt.com#page=20))

Your own [Lean formalisation of the elimination step](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Elimination.lean#L152-L162) explicitly describes it as right-end Rauzy–Veech elimination.

So I'd call it **a discrete variant of Rauzy–Veech induction**.

### Suggested chapter 10 caption

```text
To build shortcuts for the inverse BWT, mibz2 uses a discrete variant of Rauzy–Veech induction

Here we join two LF strips to replace 2 steps with 1 for all 6 occurrences of “an” in our 3 bananas

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

Or, if you'd prefer to explain the general mechanism:

```text
mibz2 uses a discrete variant of Rauzy–Veech induction to construct the first-return words

Joining two LF strips composes their mappings and concatenates their words, computing a whole group of shortcuts at once

✍️ https://lmmx.github.io/mibz2/stages/induction/
```

I slightly prefer the first for social media. The three bananas make the rather formidable mathematical terminology immediately tangible.

## 065 Louis

claude: Yes, introduce Rauzy–Veech induction here. A single join is one step of it, and the whole method is just that step repeated.

**What a join does:** suppose one strip lands on rows where another strip starts. Each is a constant offset (your chapter 7 caption), and two constant offsets in a row are just one constant offset. So you can replace both moves with one, and stick their words together. The rows where they met aren't needed any more, so they're removed.

**In your code** (`eliminate`, in `src/open/endpoint/out_scratch_flat.rs`):
- It only ever looks at the **last strip on each side**, `x` and `y`. They always end at the same row, so there's nothing to search for.
- It compares their widths and removes that many rows: `w = aw.min(bw)`.
- It joins their words: `put(word(x), word(y))`.
- If one strip is wider, the leftover part stays for a later join. That's the splitting you see in the video.
- It repeats until only the retained rows are left. In Wikidata that's about 11,500 joins per block, each removing **about 79 rows on average**.

```
When one LF strip leads into another, we can join them: two constant offsets in a row make one, and we concatenate their words

Each join in Wikidata removes ~79 rows on average. Repeating it is called Rauzy-Veech induction

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

It's 251 characters on Twitter and 299 on Bluesky. The link fits well: its introduction explains this same step, using "trays" for strips, and then names Rauzy–Veech induction. That post is about your earlier experimental version, which keeps joining until one strip is left. The version in the film stops at the retained rows.

That difference is what chapter 11 can cover: stopping early is what gives you first-return words for the smaller table.

## 066 ChatGPT

I think Claude's explanation of **two constant offsets composing into one** is particularly useful because it builds directly on your chapter 7 caption.

I'd incorporate that, but save the Wikidata statistics for chapter 13. I'd also retain the qualification about discrete Rauzy–Veech induction.

```text
mibz2 uses a discrete variant of Rauzy–Veech induction to construct shortcuts for the inverse BWT

Where two LF strips overlap, we can add their offsets and concatenate their words, eliminating multiple intermediate lookups at once

✍️ https://lmmx.github.io/mibz2/stages/induction/
```

Or, slightly more approachable:

```text
When one LF strip leads into another we can join them by adding their offsets and concatenating their words

This lets us compute many shortcuts at once using a discrete variant of Rauzy–Veech induction

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

I prefer the second. You're introducing the mathematical name **after** explaining the operation, which makes it considerably less intimidating.

## 067 Louis

claude: ChatGPT is right, and it caught something I'd missed. **"A discrete variant of"** is worth including: the classical version doesn't allow two strips of equal width, and the very first join in your video is exactly that. I also checked its table against the video's example, and all six rows are correct.

I'd still join its two captions together. The first has the bananas but doesn't say what a join is, and "our 3 bananas" only makes sense if you've seen the video. The second explains the join but has no example.

```
mibz2 builds its shortcuts with a discrete variant of Rauzy–Veech induction

Joining two LF strips adds their offsets and concatenates their words. One join turns 2 steps into 1 for all 6 “an”s in “banana, banana, banana”

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

It's 249 characters on Twitter and 297 on Bluesky.

"Adds their offsets" links back to your chapter 7 post, where a strip was "just a constant offset". In the video's example, the "a" strip moves you +9 rows and the "n" strip moves you −12, so the joined strip is −3 and writes "an".

## 068 ChatGPT

I think this is very close. I'd just restore the actual example text from the film and replace “6 ‘an’s” with something slightly more natural.

```text
mibz2 uses a discrete variant of Rauzy–Veech induction

Joining LF strips adds their offsets and concatenates their words. One join turns 2 steps into 1 for all 6 occurrences of “an” in “a banana, a banana, a banana!!!!!!”

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

This ties together three things you've already introduced in the thread:

- **Chapter 6:** reducing dependent memory accesses.
- **Chapter 7:** LF strips as constant offsets.
- **Chapter 9:** constructing return words.

And it gives a concrete example of why joining strips is worthwhile. I'd go with this.

## 069 Louis

When one LF strip leads into another, we can join them by adding their offsets and concatenating their words

This lets us compute many shortcuts at once using a discrete variant of Rauzy–Veech induction

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/  — So I like this version, but it still has some leftover space to add more text. And I think that might be really useful here rather than just name drop Rauzy–Veech induction. Surely we can do something beyond just naming it

## 070 ChatGPT

Yes, I think the missing detail is **why we join those particular strips**. Rauzy–Veech induction gives us a systematic way of shrinking the map, working from its right-hand end.

I'd incorporate that:

```text
We join the rightmost pair of LF strips by adding their offsets and concatenating their words

Each join shrinks the map by the width of the narrower strip. This is a discrete variant of Rauzy–Veech induction

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

This also gives the viewer some context for why, halfway through the animation, we split a strip of width 6 into two strips of width 3.

## 071 Louis

No, I mean there's still a lot of extra space to add more detail about what you mean. Like, nobody reading that would know what Rauzy–Veech induction is. I presume you want to add more detail about that after you name drop it

## 072 ChatGPT

I'd explain the underlying mathematical idea of induction itself, which also ties back to your previous post about first returns.

```text
We join LF strips by adding their offsets and concatenating their words

This is a discrete variant of Rauzy–Veech induction. The idea is to repeatedly shrink the map, replacing excursions outside the smaller map with a single hop back in

✍️ https://lmmx.github.io/mibz2/blog/2026-11-10-rauzy-veech-reconstruction/
```

The important intuition is that **we're constructing a new, smaller dynamical system which reproduces the behaviour of the original whenever it visits the remaining rows**. That's what induction means in this context.

## 073 Louis

ok so for chapter 11 how do i explain what we’ve actually proved in Lean and how it relates to the joins? can you ground it in my code again. this is my favourite visual so we have to make this really good

## 074 ChatGPT

I think the most interesting thing about your proof, and particularly in the context of this animation, is that **you could pause after any of the joins and the mathematical invariant would already hold**.

It's a stronger statement than simply saying that the decompressed text eventually comes out correctly.

## What you've actually proved

The central theorem is [`WordIET.step_represents`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Elimination.lean#L935-L972):

```lean
theorem step_represents [DecidableEq ι]
    {n : ℕ} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {S : WordIET α ι} (h : S.Represents π L) :
    S.step.Represents π L := by
```

In plain English, if our current representation correctly describes the original permutation and its return words, performing another elimination step produces a representation that is still correct for the remaining rows.

Your [`Represents`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Elimination.lean#L295-L302) definition explicitly requires two properties for every surviving row:

| Lean property | What it guarantees |
|---|---|
| `eval_eq` | The shortcut takes us to the correct next surviving row. |
| `wordAt_eq` | The shortcut reproduces exactly the sequence of bytes the original walk would have written along the way. |

Both properties matter independently.

## Why the banana example illustrates this particularly well

I went back through your fixture and noticed something worth drawing attention to.

Consider these two paths through the original BWT:

| | First path | Second path |
|---|---|---|
| Starting row | 14 | 13 |
| Original steps | 9 | 9 |
| Return word | `a banana,` | `a banana,` |
| Destination row | **2** | **1** |

They produce identical bytes but arrive at different destinations.

A shortcut could reproduce the correct text and still send us to the wrong place, corrupting the subsequent walk. Your proof establishes both aspects of correctness.

I also independently replayed all 14 joins from the animation fixture and checked the first-return invariant at every intermediate stage. All 248 comparisons across the surviving positions passed.

## How this relates to your Rust implementation

Remember the concatenation from chapter 10:

```rust
let word = self.tape.put(self.word(x), self.word(y));
```

The corresponding operation in your Lean model, [`WordIET.step`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Elimination.lean#L162-L185), is simply:

```lean
let w' := S.word x ++ S.word y
```

Your proof covers all four cases of the elimination algorithm, including the unequal-width splits we saw in chapter 10.

There's also a further theorem, [`tourReadout_bwt`](https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/Inversion.lean#L225-L240), establishing that reading out the resulting return words under its stated conditions reconstructs the original BWT input.

The qualification worth preserving is that you've formally verified the mathematical model. The correspondence between that model and the optimised Rust implementation is tested separately.

## Suggested chapter 11 caption

Given that this is your favourite visual, I'd actually make that personal.

```text
My favourite bit of the animation 🍌

You can pause after any join and pick a shortcut

We’ve proved in Lean that every shortcut in our model writes the same bytes and lands on the same row as the BWT steps it replaces

✍️ https://lmmx.github.io/mibz2/stages/induction/
```

Or, if you'd prefer something more explicitly mathematical:

```text
There’s an invariant here which holds after every join

For every remaining row, both the first-return word and the destination must agree with the original BWT walk

We’ve formally proved this in Lean for a mathematical model of the algorithm

✍️ https://lmmx.github.io/mibz2/stages/induction/
```

**I'd go with the first.** Inviting someone to pause the animation at any point is a particularly nice way of communicating what an inductive proof establishes. It gives them a reason to look closely at the visual while appreciating the maths behind it.

## 075 Louis

no dont like that at all. stop focusing on whatever you are and think about what the reader is seeing. “you can stop at any point and get an invariant” means nothing to a viewer

## 076 ChatGPT

The visual is showing **the paths getting shorter as the words get longer**. Then we unfold one of those words to reveal the original walk it replaces. That's what I'd draw attention to.

```text
As we eliminate rows, the first-return words grow longer

Here we unpack one of them (“a banana,”) to reveal the 9 steps it replaces

We’ve proved in Lean that each shortcut in our model preserves both the output and destination

✍️ https://lmmx.github.io/mibz2/stages/induction/
```

The reader can see the proposition being illustrated before you tell them it's been formally proved.

## 077 Louis

add a line after “replaces.” to talk about what we see: the blocks stack up

## 078 ChatGPT

```text
As we eliminate rows, the first-return words grow longer

Here we unpack “a banana,” to reveal the 9 steps it replaces.

The blocks stack up to form the words we’ll write in each hop

We’ve proved in Lean that our model preserves both output and destination

✍️ https://lmmx.github.io/mibz2/stages/induction/
```

## 079 Louis

ok so for chapter 12 how do i explain how we actually get the original text back in 6 hops? can you ground it in my code again

## 080 ChatGPT

I think the nicest detail here is that **the final run of exclamation marks spans two different first-return words**. It brings us right back to chapter 2, when we first compressed them.

I traced the six hops through your [actual animation fixture](https://github.com/lmmx/mibz2/blob/main/research/explainer-film/fixtures/mini.json).

| Hop | From → To | Word written |
|---|---|---|
| 1 | 14 → 2 | `a banana,` |
| 2 | 2 → 13 | ` ` (space) |
| 3 | 13 → 1 | `a banana,` |
| 4 | 1 → 12 | ` ` (space) |
| 5 | 12 → 0 | `a banana!!!!` |
| 6 | 0 → 14 | `0x02` |

We're back at row 14, where we started. We've recovered all 33 bytes in their original pre-BWT order.

**In your code**, there are two distinct operations here.

- [`emit()` in src/open.rs](https://github.com/lmmx/mibz2/blob/main/src/open.rs#L3179-L3205) illustrates the walk particularly clearly. Each lookup gives us the next row and a dictionary code whose corresponding word we copy into the output.
- [`find_runs_scalar()` in src/rle.rs](https://github.com/lmmx/mibz2/blob/main/src/rle.rs#L514-L529) recognises four identical consecutive bytes and interprets the following byte as the number of additional copies to write.

So the final hop contains no actual text whatsoever. It's entirely an instruction to repeat the preceding character twice more.

**Suggested caption**

```
Starting at row 14 we follow the links between the gold rows, concatenating their first-return words

That’s the BWT inverted in 6 hops instead of 33 steps!

The 5th hop ends in !!!! and the 6th is just a count telling us to add 2 more

✍️ https://lmmx.github.io/mibz2/stages/settle/
```

I'd use the Settle docs here because they explain precisely how we undo that initial run-length encoding to recover the original text.

## 081 Louis

no you have over-done it and used terms we are not using in the code like “gold rows”… hops vs steps is fine but you dont build intuition if you just point at visuals and dont ground back to reality

## 082 ChatGPT

The intuition to bring back from chapter 6 is that we’re still pointer chasing, but we get more bytes out of each dependent lookup.

```
We’re still pointer chasing, but we can now read “a banana,” in a single hop rather than chasing 9 pointers

6 hops recover all 33 bytes of our block, leaving us to undo the initial run-length encoding to get our original text back

✍️ https://lmmx.github.io/mibz2/stages/settle/
```

## 083 Louis

ok so for chapter 13 how do i explain how this scales up to a real block from Wikidata and why we interleave 12 walks on a single thread? can you ground it in my code again. is this what we call the ‘tour’ or is that something else…

## 084 ChatGPT

Yes, **the tour is the traversal of the smaller lookup table** we built in chapters 8–11. We already did a tour in chapter 12, albeit in just six hops.

What's new here is that we can split the tour into independent walks.

### How well does this scale?

From your [Wikidata block fixture](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/fixtures/block.json):

| | Wikidata block |
|---|---:|
| Original rows | 899,931 |
| Thick runs (17+ bytes) | 3,448 |
| Rows covered by thick runs | 810,057 |
| Joins performed | 11,215 |
| Retained rows | 89,874 |
| Distinct first-return words | 817 |

So you've reduced the pointer chasing by 90%, and the lookup table from 3.6 MB to 360 KB.

### Why interleave 12 walks?

Remember the problem from chapter 6. We can't issue the next memory request until the previous one tells us where to look.

But that's only true **within a single walk**. There's nothing stopping us starting another walk elsewhere in the same block.

Your implementation in [`out_tail_tour.rs`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1592-L1719) does something quite interesting here.

- It marks 96 starting points (anchors) in the smaller table.
- It advances 12 independent walks at a time, recording dictionary codes.
- When a walk reaches another anchor, it picks up a fresh starting point.
- [`trace_cycle()`](https://github.com/lmmx/mibz2/blob/master/src/open/out_tail_tour.rs#L1958-L1971) determines the order in which those 96 segments belong.

This is called **memory-level parallelism (MLP)**. A single CPU core can have multiple independent memory requests outstanding simultaneously.

And 12 specifically comes from your optimisation targeting the 12 line fill buffers on Intel Skylake/Comet Lake. Your specialised implementation frees up enough registers to maintain 12 independent walk states.

### Suggested caption

```
On this block from Wikidata, 11,215 joins reduce 899,931 steps to 89,874 hops

We can start at any retained row, so we interleave 12 walks on a single thread, allowing the CPU to overlap memory requests (memory-level parallelism)

✍️ https://lmmx.github.io/mibz2/concepts/film/#wikidata
```

I'd introduce *memory-level parallelism* here over *tour*. It's the genuinely new concept in this chapter, and it brings us back to the original motivation for the algorithm.

## 085 Louis

i am not happy with linking to the “concepts from the film” page, which links through to the stages docs while saying that they are stale! we should just get this updated. give me a prompt for a session to fix this

## 086 ChatGPT

```text
Please bring the mibz2 documentation on the tour and pointer chasing up to date with the shipped implementation.

I'm currently publishing the explainer film chapter by chapter on social media, and want to link directly to the relevant stages documentation for chapter 13 (the Wikidata block). However, docs/site/concepts/film.md currently links to the chase documentation with a caveat that it describes an earlier eight-walker implementation.

I'd like to fix the underlying documentation rather than maintain this caveat.

Start by reading:
- docs/site/stages/chase.md
- docs/site/concepts/film.md
- docs/site/stages/spelling.md
- src/open/out_tail_tour.rs
- Cargo.toml
- research/explainer-film/EVIDENCE.md
- research/explainer-film/fixtures/block.json

Trace the actual current implementation, including default feature selection, and update the documentation accordingly.

In particular, cover:
- What the tour is, and the distinction between chasing and spelling.
- How we partition a single tour into 96 independently walkable segments using anchors.
- How anchors are selected, how walkers terminate and get reassigned, and how trace_cycle recovers segment order.
- Why interleaving independent pointer chases on a single thread exploits memory-level parallelism (MLP).
- The 12-lane implementation for 17/18-bit retained row indices, its register allocation and microarchitectural motivation, and when the eight-lane implementation is still used.
- How the recorded word codes are subsequently consumed by spelling.

Use the real Wikidata block from the film as a concrete worked example where helpful (899,931 rows, 11,215 joins, 89,874 retained rows). Verify all figures against the fixture.

Audit the rest of the documentation for stale descriptions of the tour, including diagrams, cross-references and any generated documentation sources. Remove the outdated caveat from the film page once the stages documentation is accurate.

Be careful to distinguish historical benchmark measurements from descriptions of the current algorithm. Preserve valid historical measurements with their version attribution. Don't silently reinterpret old benchmark results as measurements of the new implementation.

Keep the existing technical depth and editorial style of the documentation. I want the chase page to work as a standalone explanation for someone arriving directly from the film, while remaining useful to someone studying the implementation.

This is a documentation task. Don't change decoder behaviour.

Build and validate the docs, check internal links, and summarise what was stale, what you corrected, and any remaining discrepancies between the documentation, film and implementation.
```

That should leave you with [The tour’s chase](https://lmmx.github.io/mibz2/stages/chase/) as the natural direct link for chapter 13.

## 087 Louis

no im still not happy with this. go look in the journal for when we introduced this, we are being super basic here and acting like there is nothing worth saying about this beyond counting !

```

On a sample Wikidata block, ~11K joins reduce ~900K steps to ~90K hops

A walk can start at any retained row, so we interleave 12 on a single thread, letting the CPU overlap their memory requests (memory-level parallelism)

✍️ https://lmmx.github.io/mibz2/concepts/film/#wikidata 
```

and no i dont wanna link to the decoder as a film page!!

## 088 ChatGPT

The [original journal entry from 27 October](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-27-bz2-decoder.md#the-walk-and-prior-work) actually identifies what's distinctive about your implementation.

Interleaving multiple traversals of a BWT inversion comes from Kärkkäinen, Kempa and Puglisi (2012). Their approach assumes the compressed file contains information about where the segments end. **bzip2 doesn't supply that information.** You have to discover it yourself.

Your solution is particularly neat. Every starting point doubles as a stopping point. Whichever starting point a walk encounters tells you which segment follows it.

There's another interesting problem you explored in November. Why have 96 starting points for 12 walks? Evenly spaced rows in the lookup table needn't be evenly spaced in the original text. Having spare segments lets shorter walks pick up more work while longer ones finish.

You even [modelled this mathematically in the research blog](https://lmmx.github.io/mibz2/blog/2026-11-26-from-bottlenecks-to-better-algorithms/#lanes), using the expected longest interval between randomly sampled points on a circle.

**I'd make the caption about discovering the order of the segments.**

```
bzip2 gives us a single starting row per block

Here we mark 95 more, letting us interleave 12 walks on one thread to overlap memory reads

Each walk ends at another’s starting point, telling us how to piece the text back together

✍️ https://lmmx.github.io/mibz2/blog/2026-11-26-from-bottlenecks-to-better-algorithms/#lanes
```

That link goes straight to the diagram explaining the original multi-lane design proposal, including the mathematics of choosing more starting points than lanes.

The video already communicates the reduction from 900K to 90K. The caption can explain something the narration leaves unanswered.

## 089 Louis

i feel you gave lots of ideas here but then compressed it too far… i cant really see all the detail here as it relates to the video

## 090 ChatGPT

I think the missing connection is that **chapter 13 is showing two different ways of tackling the same pointer-chasing problem**.

The first minute is about reducing the number of dependent memory accesses. The last 26 seconds are about overlapping the ones we couldn't eliminate.

And having checked the actual animation data, there are some really interesting details behind both visuals.

### 14:53 — Scaling up from bananas

The remarkable thing about the Wikidata block is the distribution of its runs.

| | Runs | Rows |
|---|---:|---:|
| Thin | 47,736 (93.3%) | 89,874 (10%) |
| Thick | 3,448 (6.7%) | 810,057 (90%) |

So we can afford to ignore the vast majority of runs when constructing shortcuts and still eliminate 90% of the walk.

That's what makes the thin/thick distinction from chapter 8 worthwhile in practice.

### 16:00 — The 12 moving dots

The animation shows 96 segments of their **actual measured lengths**. I pulled these from [the film fixture](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/fixtures/block.json).

- Shortest segment — 3 hops
- Longest segment — 4,557 hops
- Average segment — 936 hops

Although we space the starting points evenly across the lookup table, they're very unevenly spaced along the tour.

That's why you want considerably more starting points than simultaneous walks. When one finishes early, it can pick up another segment.

The animation even shows the individual hops being interleaved on the timeline underneath, before speeding up to show the whole process.

### What I'd actually post

I think this chapter warrants a supplementary tweet.

**13a — With the video**

```text
Only 7% of the runs in this Wikidata block are “thick” (17+ identical bytes) but they cover 90% of the BWT

That leaves ~90K hops. We interleave 12 walks on one thread so the CPU can overlap their memory requests

✍️ https://lmmx.github.io/mibz2/blog/2026-11-02-memory-level-parallelism/
```

**13b — Follow-up**

```text
Why 96 starting points for 12 walks?

They’re evenly spaced in the table but anywhere from 3 to 4,557 hops apart on the tour

Having spare starting points lets us begin another walk as soon as a short one finishes

✍️ https://lmmx.github.io/mibz2/blog/2026-11-26-from-bottlenecks-to-better-algorithms/#lanes
```

That second link is particularly worthwhile. You've actually derived the expected length of the longest segment using harmonic numbers in that article. It's a lovely example of how the mathematics informs an implementation decision that might otherwise look like an arbitrary tuning parameter.

## 091 Louis

no there will be no multi tweet posts it is one tweet per video. and i want you to get more info in one, there is still loads of chars unused

## 092 ChatGPT

```text
On this Wikidata block, 7% of BWT runs account for 90% of rows (~900K steps → ~90K hops)

We mark 96 starts and interleave 12 walks on one thread to overlap memory reads. The mark each walk hits tells us which piece comes next

✍️ https://lmmx.github.io/mibz2/blog/2026-11-02-memory-level-parallelism/
```

## 093 Louis

you are still overcompressing!! there is info we could give here to ground it in the code you are omitting. i was able to type “
abcdefghijklmnopqrstuvwx” before hitting the char limit on twitter

## 094 ChatGPT

```text
On this Wikidata block, 7% of BWT runs cover 90% of rows (~900K steps → ~90K hops)

We mark 96 retained rows as anchors and interleave 12 walks on one thread to overlap memory reads

Each walk records which anchor it hits so we can reassemble the text

✍️ https://lmmx.github.io/mibz2/blog/2026-11-02-memory-level-parallelism/
```

This uses the full Twitter allowance and introduces **anchors**, the actual mechanism your `chase_pages()` and `trace_cycle()` implementations use to split and reassemble the tour.

## 095 Louis

ok so what comes after chapter 13…

## 096 ChatGPT

**Chapter 14 — Where does the time go?** (16:26–17:45)

This is where we address the obvious question from chapter 13. If we've eliminated 90% of the pointer chasing, why aren't we decompressing 10× faster?

The interesting finding is that **constructing the shortcuts actually costs more than traversing them**.

| Decoding stage | CPU cycles |
|---|---:|
| Huffman decoding and MTF | 21% |
| Constructing shortcuts | 29% |
| Following links and writing words | 26% |
| RLE expansion and CRC verification | 20% |
| Other | 4% |

Measured on Wikidata, single-threaded, v0.5.33.

### How this relates to your code

Your [`OpenCells` admission logic](https://github.com/lmmx/mibz2/blob/master/src/open.rs#L2326-L2379) decides whether constructing shortcuts is worthwhile for each block.

For example, ordinary prose typically has shorter runs. Your test corpus would retain around 42% of its rows, exceeding the 27% threshold you apply to blocks of that density. So you fall back to `Segmented`, which interleaves 32 walks over the full transformation vector.

You're still exploiting memory-level parallelism either way.

### Suggested caption

```text
On Wikidata, building shortcuts took 29% of CPU cycles vs 26% to follow them and write the words (v0.5.33, 1 thread)

mibz2 chooses per block. In prose the runs are often so short it’s cheaper to interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/stages/
```

This also sets up chapter 15 quite naturally. The decoder chooses *how* to invert each block, but the caller chooses how to supply the compressed data.

## 097 Louis

hm i tried to combine but it is over char limit:

10x fewer hops isn’t 10x faster: it takes longer to make the shortcuts than to use them (29% vs 26% of decoding time measured in CPU cycles, v0.5.33, 1 thread)

The hardest rows to skip are in random IDs: 5% of the text in Wikidata, but 62% of the 1-row runs

mibz2 chooses per block. In prose the runs are often so short it’s cheaper to interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/ 

## 098 ChatGPT

I'd keep all three points and let the video supply the benchmark conditions.

```text
10× fewer hops ≠ 10× faster. Building shortcuts took 29% of CPU cycles vs 26% to use them

In 6 Wikidata blocks, statement IDs made up 5% of the text but 62% of 1-row runs

For prose we often interleave 32 walks instead

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
```

**297 characters on Bluesky**, with room on Twitter. I kept “statement IDs” specifically because your research found that other identifiers, particularly repeated reference hashes, behave quite differently.

## 099 Louis

not long enough, overcompressed. here is what i fit in the char limit:

10x fewer hops isn’t 10x faster: making shortcuts takes 29% of CPU cycles, using them 26%

Random IDs are hardest to skip: 5% of text, 62% of 1-row runs

If runs are too short (e.g. prose) we interleave 32 full-table walks

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
abcdefghijklmnopqrstuvwxyz
ab

## 100 ChatGPT

```text
10x fewer hops isn’t 10x faster. Building shortcuts took 29% of CPU cycles, using them 26%

In 6 Wikidata blocks, random statement IDs were 5% of the text but 62% of 1-row runs

If runs are short (e.g. prose) we interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
```

279/280 on Twitter. “32 walks over the full table” also avoids implying that we traverse the entire table 32 times.

## 101 Louis

ok here is claudes suggestion

You had 30 characters spare, so I've put the missing words back in:

```
10x fewer hops isn’t 10x faster: making the shortcuts takes 29% of CPU cycles, and using them 26%

Random IDs are hardest to skip: 5% of the text but 62% of 1-row runs

If runs are too short (e.g. in prose) we interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
```

It's 277 characters on Twitter.

I'd been cutting captions down to fit Bluesky's 300 with the full link counted. That was costing you about 30 characters every time, so I'll write to Twitter's 280 from now on.

## 102 ChatGPT

I prefer Claude’s phrasing, but I'd spend the extra characters on specifying *which* random IDs and grounding the measurements in Wikidata.

```
10x fewer hops isn’t 10x faster. We spent 29% of CPU cycles making shortcuts and 26% using them

Random statement IDs were 5% of our Wikidata sample but 62% of 1-row runs

If runs are too short (e.g. in prose) we interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
```

**280/280 on Twitter.** Past tense also makes clear these are benchmark results, rather than universal proportions.

## 103 Louis

no i prefer yours:

10x fewer hops isn’t 10x faster. Building shortcuts took 29% of CPU cycles, using them 26%

In 6 Wikidata blocks, random statement IDs were 5% of the text but 62% of 1-row runs

If runs are short (e.g. prose) we interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/ 

…but there are 15 chars to use. what grammatical or sentence parts can we add to flesh out this rather than have it look choppy and note like

## 104 ChatGPT

I'd add **“we spent”**, **“made up”** and **“as in prose”**. They give the sentences a much more conversational rhythm.

```text
10x fewer hops isn’t 10x faster. We spent 29% of CPU cycles building shortcuts and 26% using them

In 6 Wikidata blocks, random statement IDs made up 5% of the text but 62% of 1-row runs

When runs are short, as in prose, we interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
```

That's 13 extra characters.

## 105 Louis

no hold on this was near the char limit, can we make it more legible while not going over char count:

10x fewer hops isn’t 10x faster. Building shortcuts took 29% of CPU cycles, using them 26%

In 6 Wikidata blocks, random statement IDs were 5% of the text but 62% of 1-row runs

If runs are short (e.g. prose) we interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/ 

## 106 ChatGPT

```text
10x fewer hops isn’t 10x faster. We spent 29% of CPU cycles on setup and 26% on the walk

In 6 Wikidata blocks, random statement IDs made up 5% of the text but 62% of 1-row runs

With short runs, as in prose, we interleave 32 walks over the full table

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/
```

**279/280 on Twitter.** Slightly more conversational, with complete sentences and no parenthetical abbreviations.

## 107 Louis

ok i went with

10x fewer hops isn’t 10x faster. 29% of CPU cycles can go on their setup + 26% on the walk

In 6 Wikidata blocks, random IDs made up 5% of the text but 62% of 1-row runs. With short runs, as in prose, we interleave 32 walks over the full table instead.

✍️ https://lmmx.github.io/mibz2/blog/2026-11-20-where-the-decoding-work-goes/ 

## 108 ChatGPT

That reads naturally, and the Wikidata finding gives the reader something extra beyond the narration.

Chapter 15 is **Three ways to call it**. The important transition is from parallelism *within* a block (multiple walks on one thread) to parallelism *across* blocks (multiple threads decoding different blocks).

The interesting question becomes how we find the block boundaries in the first place.

## 109 Louis

ok so for chapter 15 how do i explain how we find the block boundaries and why having the whole file in memory makes such a difference? can you ground it in my code and the journal again. I feel like the video was a bit unnaturally worded and never used the word ‘function’ or ‘library API’ etc i think it just said “call” which was weird but i am sticking with it lol

## 110 ChatGPT

I think the interesting thing to lead with here is that **both readers were benchmarked with the compressed file already in RAM**. The performance difference comes from what the library API allows you to do with it.

### How do we find the block boundaries?

bzip2 compresses each block independently, but doesn't store its compressed length in the header. You can't simply read a length and jump ahead to the next block.

However, every block begins with a 48-bit magic number. From your [`src/block.rs`](https://github.com/lmmx/mibz2/blob/master/src/block.rs#L12-L14):

```rust
pub const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
pub const END_MAGIC: u64 = 0x1772_4538_5090;
```

Incidentally, those are the decimal digits of π and √π, encoded as hexadecimal digits.

There are two complications:

- The markers can start at any **bit offset**, even halfway through a byte.
- The same sequence of bits could occur by chance inside the compressed data.

### How your two reader APIs differ

**`BzReader::parallel`** accepts any implementation of Rust's `Read` trait, including a pipe or network stream.

Your [`scanner()`](https://github.com/lmmx/mibz2/blob/master/src/parallel.rs#L1584-L1654) thread decodes the variable-length Huffman codes until it encounters the end-of-block symbol, then hands the decoded symbols to a worker.

Eventually the workers consume blocks faster than that single thread can supply them. That's why the graph flattens out in the video.

**`BzReader::parallel_in_memory`** has random access to the entire compressed input.

On the optimised path:

- [`candidates()`](https://github.com/lmmx/mibz2/blob/master/src/pooled/par_fused.rs#L85-L130) divides the compressed input between threads to search for block markers simultaneously.
- Workers independently decode candidate blocks, including their own Huffman decoding.
- [`Walk::try_next()`](https://github.com/lmmx/mibz2/blob/master/src/pooled/par_fused.rs#L504-L557) checks which candidates actually belong to the sequence of blocks, using the exact bit position where each preceding block ended.

That last part is particularly clever. **You can start decoding a block before you've established that it's a real block.** You only need to establish that before returning its contents.

### What I found in the journal

Your [10 November investigation](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-10-parallel-scan.md) calls this *“found by magic, accepted by chain”*.

Interestingly, the original experiment didn't improve performance on the main Wikidata workload. The [24 November journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-24-algorithm-level/pooled-scan/registration.md#L29-L42) explains why. At the time, the workers were still sufficiently expensive that the scanner wasn't the bottleneck.

Your subsequent improvements to BWT inversion exposed that bottleneck. So there's a very natural connection to the preceding chapters.

### Suggested caption

```text
We benchmarked both mibz2 readers with the file in RAM

BzReader::parallel uses one thread to find each block’s end by decoding its Huffman codes

BzReader::parallel_in_memory lets threads scan ahead for 48-bit block markers and decode their own blocks

✍️ https://lmmx.github.io/mibz2/blog/2026-12-17-in-memory-reader-one-block-at-a-time/
```

**280/280 on Twitter.** I'd name the actual Rust functions here to compensate for the slightly abstract use of “calls” in the narration. The third function, `decode_parallel`, gets its proper explanation in chapter 16.

## 111 Louis

er, you only mention 2? i thought we had 3

## 112 ChatGPT

Yes, three! Two return a reader and one returns a `Vec<u8>`. I was unnecessarily saving the third for chapter 16.

The two in-memory APIs can both parallelise block discovery, so we can introduce them together.

```text
bzip2 doesn’t store compressed block lengths

BzReader::parallel uses one thread to find each block’s end by decoding Huffman codes

With the file in RAM, BzReader::parallel_in_memory and decode_parallel can scan for 48-bit block markers in parallel

✍️ https://lmmx.github.io/mibz2/blog/2026-12-17-in-memory-reader-one-block-at-a-time/
```

Then chapter 16 can explain the distinction between streaming the decompressed output and returning it all at once.

## 113 Louis

i think you have good points to add: my version as of now comes from claude but can you add to it? it has 19 chars spare

bzip2 blocks start with the digits of π, but doesn’t tell us where they are

When streaming, one thread finds them in order, so Wikidata levels off at ~5.7 GB/s. In memory, all threads can search for pi at once: ~7.8 GB/s on 10 cores

✍️ https://lmmx.github.io/mibz2/blog/2026-12-17-in-memory-reader-one-block-at-a-time/ 

## 114 ChatGPT

I'd use the extra space to show the actual magic number and explain how the streaming reader finds each boundary.

```text
Each bzip2 block starts with a 48-bit marker (0x314159265359, from π) but has no length field

When streaming, one thread reads Huffman codes to find each block’s end (~5.7 GB/s on Wikidata)

In memory, all 10 cores can search for π at once (~7.8 GB/s)

✍️ https://lmmx.github.io/mibz2/blog/2026-12-17-in-memory-reader-one-block-at-a-time/
```

**280/280 on Twitter.** Exactly 19 extra characters.

## 115 Louis

ok fabulous:

```
Each bzip2 block starts with a 48-bit marker (0x314159265359, from π) but has no length field

When streaming, one thread reads Huffman codes to find each block’s end (~5.7 GB/s on Wikidata). In memory, all 10 cores can search for π at once (~7.8 GB/s)

✍️ https://lmmx.github.io/mibz2/blog/2026-12-17-in-memory-reader-one-block-at-a-time/ 
```

next!

## 116 ChatGPT

**Chapter 16 — Choosing a call**

I'd ground this in the difference between the compressed and decompressed file sizes. Your Wikidata sample is 11.85 MB compressed and 209.7 MB decompressed.

The interesting distinction is that having the entire **input** in memory doesn't mean you need to hold the entire **output** in memory too.

Your [22 December journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-22-output-memory-is-the-lever.md) explores how expensive obtaining fresh memory from the OS can be. Both `BzReader` APIs avoid much of that expense by recycling their block buffers.

```
Our 12 MB Wikidata sample expands to 210 MB

BzReader::parallel takes a stream and BzReader::parallel_in_memory takes the whole file. Both reuse buffers as you read the output block by block

decode_parallel returns all 210 MB in one Vec<u8>

✍️ https://lmmx.github.io/mibz2/getting-started/which-api/
```

**269/280 on Twitter, 300/300 on Bluesky.** This is also the natural place to link to your API selection guide.

## 117 Louis

hm i like yours, i like bits of claude’s too: Chapter 16 is about **which function to choose**. The question worth answering is why `decode_parallel`, which also uses every thread, is slower than the in-memory reader. It's because of where the output goes.

- **New memory isn't free.** When a program asks for a big buffer, the OS only promises it. The real memory arrives in 4 KB pages, each the first time something writes to it, and the OS has to blank each page first. For 839 MB of output that's about 205,000 pages.
- **The readers mostly avoid that.** They hand you one block at a time, then reuse its buffer for a later block. In your measurements, `decode_parallel` triggered 218,000 of these page requests, against about 4,000 for the in-memory reader's method.
- **From your 22 December post:** at one point, 8 threads took *longer* than 4 to return the same output (112 ms against 99 ms), because one thread was doing all the copying and waiting for the memory. Now the threads write straight into the final output.

| On Wikidata, 10 threads (v0.5.36) | Speed | Peak memory |
|---|---|---|
| `decode_parallel` | 6.1 GB/s | 945 MB |
| `BzReader::parallel_in_memory` | 7.8 GB/s | 91 MB |

```
Want all the output at once? decode_parallel needs new memory for it, which the OS supplies in 4 KB pages: ~200K of them for 839 MB of Wikidata (~6.1 GB/s)

Our in-memory reader reuses its buffers as you read, for ~10x less memory and ~7.8 GB/s

✍️ https://lmmx.github.io/mibz2/blog/2026-12-22-when-returning-the-output-becomes-the-bottleneck/
```

It's 272 characters on Twitter. If you'd rather link to the guide for choosing between them, that's https://lmmx.github.io/mibz2/getting-started/which-api/, but its speed table is from v0.5.34, so it shows only 3.16 GB/s for `decode_parallel`.

## 118 ChatGPT

I'd combine the three API names with Claude's memory insight. The most striking comparison is producing **839 MB of output using just 91 MB of RAM**.

```
In our Wikidata benchmark, BzReader::parallel_in_memory produced 839 MB with just 91 MB of RAM

Like BzReader::parallel, it reuses buffers as you read block by block

decode_parallel returns all 839 MB in one Vec<u8> (~205,000 4 KiB pages)

✍️ https://lmmx.github.io/mibz2/getting-started/which-api/
```

**267/280 on Twitter, 298/300 on Bluesky.**

I'd keep the API guide here. I'd also avoid directly comparing 6.1 and 7.8 GB/s because your [film's evidence ledger](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/EVIDENCE.md) explicitly distinguishes their timing methodologies.

## 119 Louis

hmm are we able to give more guidance though, we dont wanna give vague or abstracted numbers we wanna help the viewer contextualise this

## 120 ChatGPT

I'd frame it around what the user intends to **do with the decompressed data**. For example, if you're processing a Wikidata dump line by line, why allocate memory for the entire dump?

```
To process Wikidata line by line, use BzReader::parallel for a stream or BzReader::parallel_in_memory for a .bz2 in RAM

The latter peaked at 91 MB for 839 MB of output

If you need all 839 MB at once in a Vec<u8>, use decode_parallel

✍️ https://lmmx.github.io/mibz2/getting-started/which-api/
```

This gives the memory figures a practical purpose and explains when you'd actually choose each function.

## 121 Louis

oh i really! like what claude did here: Yes. "50K pages" doesn't tell anyone what to do. The real Wikidata dump does, because it's a file people actually download and it settles the choice by itself:

```
The full Wikidata dump is a 105 GB .bz2 that expands to ~1.8 TB: stream it with BzReader::parallel (~100 MB RAM)

If the .bz2 fits in RAM, parallel_in_memory is faster. Use decode_parallel if you need all the output at once, and have RAM for it

✍️ https://lmmx.github.io/mibz2/getting-started/which-api/
```

It's 272 characters on Twitter.

Where the numbers come from:
- **105 GB:** I checked Wikimedia's server just now, and the current `latest-all.json.bz2` is 104.6 GB.
- **~1.8 TB:** this is an estimate. It assumes the whole dump expands as much as your sample does (17.7x), which is also how your benchmarks page works it out.
- **~100 MB:** your v0.5.36 measurement for the streaming reader, at 10 threads on 839 MB of output. It should stay about the same on the full dump, because the reader only keeps up to four blocks per thread at a time. Nobody has measured that on the whole file, though.

The guide you're linking to has the same three choices in its table, so the post and the page match.

## 122 ChatGPT

The full dump is a much better example. I'd add that Wikidata stores one entity per line, which gives readers a concrete reason to stream it.

```
Wikidata’s 105 GB .bz2 expands to an estimated 1.8 TB of JSON, one entity per line. Stream it with BzReader::parallel

If the .bz2 fits in RAM, use BzReader::parallel_in_memory. If you need the whole output in RAM too, use decode_parallel

✍️ https://lmmx.github.io/mibz2/getting-started/which-api/
```

**266/280 on Twitter, 297/300 on Bluesky.**

I've verified the current 104.6 GB download and the one-entity-per-line format with Wikimedia. ([dumps.wikimedia.org](https://dumps.wikimedia.org/wikidatawiki/entities/?utm_source=chatgpt.com), [wikidata.org](https://www.wikidata.org/wiki/Wikidata:Database_download?utm_source=chatgpt.com))

I'd leave out the 100 MB figure since you haven't measured peak memory on the full dump. The practical advice is stronger without that qualification.

## 123 Louis

and finally…

## 124 ChatGPT

**Chapter 17 — Fewer steps 🍌**

I'd bring it full circle with your very first caption, where you said *“when undoing those rearrangements we want to find shortcuts”*.

The nice detail is that the ordinary walk and the shortcut both start at row 14 and finish at row 2. We've preserved both the output and the destination, exactly as discussed in chapter 11.

```
And finally, back to the bananas 🍌

We started out looking for shortcuts through the BWT. Here a single hop writes “a banana,” and leaves us exactly where 9 steps would, ready to write the space

We’ve skipped 8 rows without skipping a single byte

https://github.com/lmmx/mibz2
```

I'd finish with the repository itself. That last sentence is also a nice way to summarise the entire film.

## 125 Louis

claude: The last chapter goes back to the first nine letters: nine steps the ordinary way, one hop with the shortcut. The caption can sum that up, say what it adds up to, and tell people how to get it:

```
So that’s how mibz2 works: we shortcut the steps we can group together, for fewer trips to memory

On our Wikidata sample it’s ~12x faster than lbzip2 (10 threads each), with identical output

In Rust or Python: cargo add mibz2 / pip install mibz2

🍌 https://github.com/lmmx/mibz2
```

It's 275 characters on Twitter and 280 on Bluesky, and it ends on the banana the thread started with.

**The 12x** comes from your v0.5.36 release run on the i9: 42 ms for mibz2 against 505 ms for lbzip2 2.5, each timed as a whole program reading the 12 MB sample. On one thread it's 11x. It's a Wikidata figure and ordinary text gains much less, so keep "on our Wikidata sample" in. Nobody can say you oversold it, and the Wikidata dump is what you built it for anyway.

Once it's all posted, send me the thread link or paste the final text, and I'll update `SOCIAL.md` in the repo to match what you actually posted.

## 126 ChatGPT

I'd combine Claude's benchmark and installation instructions with our banana callback. The [benchmark fixture](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/fixtures/bench.json) confirms the 12× figure.

```
And finally, back to the bananas 🍌

9 steps become 1 hop. We’ve skipped 8 rows without skipping a single byte

On our Wikidata sample, mibz2 v0.5.36 took 42 ms vs 505 ms for lbzip2 2.5 (~12x as fast, 10 threads each)

cargo add mibz2
pip install mibz2

https://github.com/lmmx/mibz2
```

**277/280 on Twitter.** That gives you the visual callback, the practical payoff and an invitation to try the library.

## 127 Louis

hang on, is the 12x comparison actually fair? can you check the benchmark harness and journal for exactly what we’re timing for mibz2 vs lbzip2 here

## 128 ChatGPT

**The 12× figure is real, but I wouldn't describe it as a like-for-like comparison of decompression algorithms.** There's an important asymmetry in the benchmark harness.

I checked the actual Rust harness at the v0.5.36 release commit, the original journal entries and the [raw benchmark records](https://github.com/lmmx/mibz2/blob/master/bench/release-scaling/2026-12-24-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.36/runs.jsonl), including independently recomputing the medians from the archived evidence.

## What are we actually timing?

| Operation | mibz2 | lbzip2 |
|---|---|---|
| Open compressed file | Yes | Yes |
| Read compressed input | Yes | Yes |
| Decompress and check CRCs | Yes | Yes |
| Launch external process | No | Yes |
| Transfer 210 MB through stdout pipe | No | Yes |
| Hash every output byte | Yes | Yes |
| Wait for subprocess exit | No | Yes |
| Write decompressed file to disk | No | No |

### mibz2

In [`examples/ab.rs`, lines 2175–2178](https://github.com/lmmx/mibz2/blob/8915673701f3867c67e6155d46f53c3b4095dbf7/examples/ab.rs#L2175-L2178), you're effectively doing:

```rust
drain(mibz2::BzReader::parallel(open()?, threads), h, last)
```

The harness consumes the decompressed data directly through the Rust library's `Read` implementation.

### lbzip2

In [the same harness, lines 1914–1917](https://github.com/lmmx/mibz2/blob/8915673701f3867c67e6155d46f53c3b4095dbf7/examples/ab.rs#L1914-L1917), you're launching:

```sh
lbzip2 -dc -n 10 wikidata.bz2
```

The [timer starts before spawning the subprocess](https://github.com/lmmx/mibz2/blob/8915673701f3867c67e6155d46f53c3b4095dbf7/examples/ab.rs#L2502-L2542). Its entire decompressed output passes through an OS pipe into the benchmark process.

Both paths then use [the same `drain()` function](https://github.com/lmmx/mibz2/blob/8915673701f3867c67e6155d46f53c3b4095dbf7/examples/ab.rs#L1273-L1292), with a 4 MiB read buffer and the same streaming hash.

## What the raw measurements say

Intel i9-10900K, 11.85 MB compressed, 209.7 MB decompressed, ten interleaved rounds per configuration.

| Requested threads | mibz2 | lbzip2 | Ratio |
|---:|---:|---:|---:|
| 1 | 225.8 ms | 2510.2 ms | 11.1× |
| 2 | 213.7 ms | 1334.8 ms | 6.2× |
| 4 | 72.6 ms | 713.2 ms | 9.8× |
| 8 | 42.1 ms | 513.1 ms | 12.2× |
| **10** | **42.1 ms** | **505.2 ms** | **12.0×** |
| 12 | 47.6 ms | 508.1 ms | 10.7× |
| 16 | 46.8 ms | 501.0 ms | 10.7× |
| 20 | 48.6 ms | 491.9 ms | 10.1× |

I also verified that:

- Both ten-thread configurations were restricted to the same ten physical cores.
- Every run returned the same output length and hash.
- The harness's paired estimate was 12.024×, with a 95% confidence interval of 11.899–12.151×.

The measurements are remarkably consistent.

## Could the pipe account for the difference?

I think it's unlikely to explain most of it. The CPU measurements are particularly revealing.

| 10-thread benchmark | mibz2 | lbzip2 |
|---|---:|---:|
| Median wall time | 42 ms | 505 ms |
| Median aggregate CPU time | 267 ms | 4,773 ms |
| Average cores occupied, approximately | 6.3 | 9.4 |

lbzip2 is consuming an enormous amount of CPU time relative to mibz2. It's certainly doing more than sitting around waiting for the benchmark to drain its pipe.

Nevertheless, the pipe imposes additional copying, system calls and scheduling overhead. **These measurements don't isolate how much of the difference that accounts for.**

## What the journal says

Interestingly, your [original 27 October bake-off](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-27-bz2-bakeoff.md#L78-L93) used a more symmetrical arrangement. Every decoder ran as a separate command writing to stdout, including the Rust libraries.

Your [subsequent harness design](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-10-27-mibz2-v2.md#L34-L55) explicitly switched to benchmarking each decoder through its own streaming interface.

That's a legitimate real-world question to benchmark. It's particularly relevant if you're deciding between embedding mibz2 in an application and consuming the output of an lbzip2 subprocess.

But I'd want a fresh matched benchmark with both decoders writing to the same kind of pipe before attributing the entire 12× improvement to the decoder itself.

## What I'd post

I'd keep the impressive numbers and make the measurement explicit.

```
Back to the bananas 🍌

9 steps become 1 hop. We’ve skipped 8 rows without skipping a byte

Decoding and hashing our Wikidata sample on 10 cores took 42 ms with mibz2 in-process vs 505 ms piping from lbzip2

cargo add mibz2
pip install mibz2

https://github.com/lmmx/mibz2
```

That's a claim I would be comfortable defending from the existing evidence.

## 129 Louis

i’m not happy with this ending :(

## 130 ChatGPT

I think we've got too caught up in selling the library at the end. You've just spent 20 minutes explaining something you've been researching for months. I'd bring a little of your personality back into it.

```
It’s taken me 20 minutes to explain how to read “a banana,” in one hop 🍌

We’ve skipped 8 rows without skipping a single byte

If you work with bzip2 I’d love to hear how mibz2 performs on your own data

cargo add mibz2
pip install mibz2

https://github.com/lmmx/mibz2
```

I'd leave the benchmark comparison out altogether. I quite like ending on an invitation to other programmers to try it out.

## 131 Louis

so my impression is that this is simply a recap post, and we should be rolling this all up into a high level intuition

## 132 ChatGPT

Exactly. The overarching insight is that **the same property of the BWT that makes it useful for compression can also be exploited to accelerate decompression.** That's what ties the entire film together.

```
The same repetition that helps bzip2 compress our data can help us decompress it faster 🍌

Long runs in the BWT let us build shortcuts for many rows at once. We still write every byte, but we no longer have to chase a pointer for each one

https://github.com/lmmx/mibz2
```

I'd end there. It brings together the motivation for the BWT, pointer chasing and your algorithm in two paragraphs.

## 133 Louis

um so isn't the intuition here along the lines that in accordance the compressibility of a file under bzip2 will be more accelerated by mibz2? or no? also i wanna draw the intuition from induction back up to user utility here 
i like this but can we get the memory level parallelism bit in there too? like we skip the steps we can and overlap the waits for the ones we can’t. 

## 134 ChatGPT

Yes, **compressibility is a useful intuition, although it isn't a direct predictor of speedup.**

What matters for induction is how much of the BWT is covered by long runs. The more rows we can eliminate together, the more worthwhile constructing shortcuts becomes.

Your [November research](https://lmmx.github.io/mibz2/blog/2026-11-19-open-returns/) illustrates this nicely. Long runs covered 89% of Wikidata's rows but only about a third of ordinary prose's.

And memory-level parallelism complements induction. One reduces the number of dependent lookups, the other hides their latency.

I really like your formulation as the closing line.

```
The same repetition that helps bzip2 compress Wikidata helps mibz2 decompress it faster 🍌

We use induction to build shortcuts across long BWT runs, then interleave independent walks

We skip the steps we can and overlap the waits for the ones we can’t

https://github.com/lmmx/mibz2
```

**278/280 on Twitter.** That brings together both of mibz2's central ideas and explains why they're useful.

## 135 Louis

i think if you asked me what i’d put at this point, i’d say that mibz2 began as a memory-level parallelism (i think the mi stood for “multiple interleaved” chains?) 

## 136 ChatGPT

I found the [original commit where you named it](https://github.com/lmmx/mibz2/commit/fdda67422f0b0ae8fd331bcbbfeedf62f5961143), on 27 October!

**mibz2 = multi-chain inversion of bzip2.**

I really like bringing the history into the closing caption. The original idea was to overlap memory waits. Induction came later, when you found a way to eliminate many of those waits altogether.

```
mibz2 (“multi-chain inversion of bzip2”) began as an experiment in memory-level parallelism

We now also use induction to turn long runs in the BWT into shortcuts

We skip the steps we can and overlap the waits for the ones we can’t 🍌

https://github.com/lmmx/mibz2
```

That last line encapsulates both generations of the algorithm.

## 137 Louis

hmmm i think maybe more like "mibz2 (“multi-chain inversion of bzip2”) began as an experiment in memory-level parallelism and from there grew to centre around Rauzy-Veech induction elimination to turn long runs in the BWT into shortcuts"? as the starting idea? unsure how to phrase nicely

## 138 ChatGPT

I'd keep the sense of evolution, but give the two ideas a sentence each. “Induction” already conveys the process of elimination in this context.

```
mibz2 (“multi-chain inversion of bzip2”) began as an experiment in memory-level parallelism

It now uses a discrete form of Rauzy–Veech induction to turn long BWT runs into shortcuts

We skip the steps we can and overlap the waits for the ones we can’t 🍌

https://github.com/lmmx/mibz2
```

I particularly like how the last sentence translates both technical terms back into plain English, in reverse order.

## 139 Louis

hm i think “it now uses” undersells it a bit, i want to convey that Rauzy–Veech induction became central to the design of the decoder. can we get that across within the char limit?

hm this is 44 chars over

mibz2 (“multi-chain inversion of bzip2”) began as an experiment in memory-level parallelism

It now uses a discrete form of Rauzy–Veech induction to turn long BWT runs into shortcuts

We skip the steps we can and overlap the waits for the ones we can’t 🍌

mibz2 can be installed from cargo/pip
Repo: https://github.com/lmmx/mibz2 

## 140 ChatGPT

I'd use **“It’s now built around”**. That conveys how fundamental induction became to the design, while keeping the original motivation.

```
mibz2 (“multi-chain inversion of bzip2”) began as an experiment in memory-level parallelism

It’s now built around a form of Rauzy–Veech induction

We skip the steps we can and overlap the waits for the ones we can’t 🍌

cargo add mibz2
pip install mibz2

https://github.com/lmmx/mibz2
```

**279/280 on Twitter.** The installation commands speak for themselves, which buys you the space for that opening.

## 141 Louis

ok this is looking like it...

```
mibz2 (“multi-chain inversion of bzip2”) began as an experiment in memory-level parallelism

It’s now built around a form of Rauzy–Veech induction

We skip the steps we can and overlap the waits for the ones we can’t 🍌

Install via uv/cargo add mibz2:
📁 https://github.com/lmmx/mibz2
```

## 142 ChatGPT

I think that's the ending. I'd only change the installation line to give both commands explicitly, so they're immediately copyable.

```
mibz2 (“multi-chain inversion of bzip2”) began as an experiment in memory-level parallelism

It’s now built around a form of Rauzy–Veech induction

We skip the steps we can and overlap the waits for the ones we can’t 🍌

uv add mibz2
cargo add mibz2

📁 https://github.com/lmmx/mibz2
```

**277/280 on Twitter.**

That penultimate paragraph really earns its place. It's the entire twenty-minute explainer distilled into fourteen words.

## 143 Louis

hmmm so this is the perfect number of chars but the first paragraph is a bit rubbish…

mibz2 (“multi-chain inversion of bzip2”) began as a memory-level parallelism idea and is now built around a form of Rauzy–Veech induction. We skip steps we can & overlap waits on any we can’t 🍌

Hope this is useful! 🤗

🐍uv add mibz2
🦀cargo add mibz2
📁 https://github.com/lmmx/mibz2 

## 144 ChatGPT

I'd give the two ideas a sentence each and restore the rhythm of your original closing line. It's too good to abbreviate.

```
mibz2 (“multi-chain inversion of bzip2”) began with memory-level parallelism. Rauzy–Veech induction is now at its core

We skip the steps we can and overlap the waits for the ones we can’t 🍌

Hope this is useful! 🤗

🐍 uv add mibz2
🦀 cargo add mibz2
📁 https://github.com/lmmx/mibz2
```

**279/280 on Twitter.**

## 145 Louis

ok i went with:

```

mibz2 (“multi-chain inversion of bzip2”) began as a way to overlap waits on memory, then induction let us avoid many of them

We skip the steps we can & overlap waits for any we can’t 🍌

FIN! 🎬 Thanks for watching! 🤗

🐍uv add mibz2
🦀cargo add mibz2
📁 https://github.com/lmmx/mibz2 
```

## 146 ChatGPT

I like that ending. You introduce the ideas in the order you discovered them, then summarise them in the order the decoder applies them.

And the opening post promised shortcuts. The closing post explains what happens when you can't take one.

A very satisfying conclusion to the thread. 🍌🎬
