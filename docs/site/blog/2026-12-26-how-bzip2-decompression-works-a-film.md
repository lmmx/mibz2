---
title: "How bzip2 decompression works, in a narrated film"
image: assets/social/blog-2026-12-26-how-bzip2-decompression-works-a-film.png
description: "A twenty-minute film follows one short text through bzip2's sort and back again, and shows how mibz2 reaches the end in six hops instead of thirty-three steps."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# How bzip2 decompression works, in a narrated film

A twenty-minute film follows one short text through bzip2's sort and back again, and shows how mibz2 reaches the end in six hops instead of thirty-three steps.
{: .post-dek }

26 December 2026 · 4 min read · [Research synthesis](#transcript)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

Most of this blog is about making one step of bzip2 decompression faster: the step that puts the letters of a text back
in order. It is hard to picture from a description, because what matters is movement. Paths run side by side, meet, and
are joined into one. So we have made a film of it.

**[Watch the film on YouTube](https://youtu.be/0XoUkFxZjSo)** (20 minutes 47 seconds, with English subtitles). It assumes no knowledge of bzip2.

<figure class="bf-fig" id="film-still">
<a href="https://youtu.be/0XoUkFxZjSo"><img src="../assets/film/poster.webp" alt="The film's opening picture. It links to the film on YouTube."></a>
<figcaption>How bzip2 decompression works, and how mibz2 speeds it up. The picture opens the film on YouTube.</figcaption>
</figure>

The film also plays on [its own page here](../concepts/film.md), beside an account in words that gives the details the narration leaves
out.

## One text, all the way through

Nearly everything in the film happens to 34 characters: `a banana, a banana, a banana!!!!!!`. They are few enough to draw every
row of bzip2's sorted table and every step of the way back. An ordinary decoder needs 33 steps, and
each has to wait for the one before. mibz2 looks for steps that always go the same way and joins them
first. After fourteen joins it crosses the same text in six hops.

We chose something so repetitive because the method lives on repetition. The small text is there to show how it
works and not how fast it is, and no speed in the film is taken from it. When the film turns to real data, it uses one block of
Wikidata, in which 899,931 steps become 89,874 hops. It also shows what that is worth, which is much less than ten times. The joins have
to be paid for, and a decoder has other work to do.

## Finding your way around

The film has 17 chapters, and each link starts it at that point.

**The problem.** bzip2 sorts the letters of a text before packing them. The film shows why that helps, how a decoder finds its way back, and why the obvious way of doing so spends most of its time waiting for memory.

- [0:00](https://youtu.be/0XoUkFxZjSo?t=0) The promise
- [0:54](https://youtu.be/0XoUkFxZjSo?t=54) Sorting the rotations
- [2:27](https://youtu.be/0XoUkFxZjSo?t=147) Packing the last column
- [3:41](https://youtu.be/0XoUkFxZjSo?t=221) What comes next?
- [4:58](https://youtu.be/0XoUkFxZjSo?t=298) Finding the right letter
- [6:33](https://youtu.be/0XoUkFxZjSo?t=393) Why it’s slow

**The shortcut.** Rows that hold equal letters travel together, so their steps can be joined before the walk begins. These six chapters build the shorter walk on the small text, ending with the six hops.

- [7:28](https://youtu.be/0XoUkFxZjSo?t=448) Rows that travel together
- [8:30](https://youtu.be/0XoUkFxZjSo?t=510) Which rows do we keep?
- [10:07](https://youtu.be/0XoUkFxZjSo?t=607) The first return
- [11:22](https://youtu.be/0XoUkFxZjSo?t=682) Joining two ribbons
- [12:55](https://youtu.be/0XoUkFxZjSo?t=775) What goes in each entry?
- [14:06](https://youtu.be/0XoUkFxZjSo?t=846) Six hops

**Real data and real programs.** The last five turn to a block of 899,931 rows from Wikidata, to where one thread's time goes, and to the three ways a program can call the decoder.

- [14:53](https://youtu.be/0XoUkFxZjSo?t=893) A block from Wikidata
- [16:26](https://youtu.be/0XoUkFxZjSo?t=986) Where does the time go?
- [17:45](https://youtu.be/0XoUkFxZjSo?t=1065) Three ways to call it
- [19:26](https://youtu.be/0XoUkFxZjSo?t=1166) Choosing a call
- [20:18](https://youtu.be/0XoUkFxZjSo?t=1218) Fewer steps

If you have eight minutes, watch from [What comes next?](https://youtu.be/0XoUkFxZjSo?t=221) to the end of [The first return](https://youtu.be/0XoUkFxZjSo?t=607). That is the
heart of it. If you only want to know which function to call, start at [Three ways to call it](https://youtu.be/0XoUkFxZjSo?t=1065).

## What has changed since it was made

The film was made from recorded runs of mibz2 0.5.36, and its breakdown of one thread's time comes from 0.5.33. The method it explains is the
one in the current release. Some of the speeds in its last chapters have moved, and there are posts about why:

- With two or three threads the parallel reader is [much faster since 0.5.37](2026-12-26-the-second-thread-ran-an-older-decoder.md), because those
  thread counts were not using the method that the film describes.
- The parallel reader and the call that returns the whole text both [gained in 0.5.38](2026-12-26-using-what-the-last-stage-already-knew.md). The first
  levels off at about 6.0 GB a second on our ten-core computer instead of 5.7, and the second reaches 6.7 on 839 MB of output instead of 6.1.

All of these are for Wikidata, which packs very well. Ordinary prose is several times slower, as the narrator also says.

For more depth, [the post that introduced the method](2026-11-19-open-returns.md) works another small example by hand, and
[the stage pages](../stages/index.md) follow the decoder through its code.

## Transcript

These are the narrator's words, chapter by chapter. Open a chapter to read it.

<details markdown>
<summary>0:00 · The promise</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=0)

When bzip2 compresses a file, it puts the letters in a different order, so that equal letters end up side by side, where they pack into very little space. To get the file back, a decoder has to undo that shuffle. The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is. For this little text, that takes thirty-three steps, each waiting for the one before. mibz2 is a faster decoder.

It finds steps that always go the same way, and joins them together before it sets off. Then six hops are enough for the same text. We'll see how that is possible, which files it helps with, and which of mibz2's calls suits your own program.

</details>

<details markdown>
<summary>0:54 · Sorting the rotations</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=54)

bzip2 cuts a large file into blocks, and packs each block separately. This little text is a block of its own, and we'll use it all the way through. bzip2 begins by shortening long repeats. It keeps four of these six exclamation marks, and then writes a count to say that there are two more. We'll meet that count again at the very end.

Next, picture a square table. The first row is the text itself. For the second row, take the first letter off the front and put it at the back. Go on like this until every letter has had its turn at the front. These rows are called rotations.

Then bzip2 sorts the rows, like words in a dictionary. The rows are numbered from zero, and our original text has ended up as row number fourteen. Now look at the six rows that start with N. In a rotation, the letter at the back is the one that came just before the front, and in the word banana, there is an A before every N. So all six rows end in A, and in the last column, those six A's stand side by side.

That is why bzip2 sorts the rows. It collects equal letters in the last column, and this is called the Burrows-Wheeler transform. bzip2 needs only the last column and the row number fourteen, so it never writes out the whole table.

</details>

<details markdown>
<summary>2:27 · Packing the last column</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=147)

The last column is easy to pack, because the same few letters keep coming back. bzip2 keeps a list of the letters in use, and it stores each letter's place in that list. Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number. The decoder keeps the same list, so it can turn the numbers back into letters. Counting from zero, the first number is two, and in place two there is an exclamation mark.

So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list. The next number is three. Look at the punctuation mark in place three. Where will it go once we've written it? Straight to the front.

So if we need the same mark again, we already know where to find it. When a letter repeats, bzip2 only stores how many more of it there are. So a run of six N's takes up hardly any space. At the end, the decoder has the whole last column again. All the right letters are there, but not in the order of the text.

</details>

<details markdown>
<summary>3:41 · What comes next?</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=221)

How can the decoder get the text back? It knows that the text is row fourteen. Let's cheat for a moment, and look at the whole table. Row fourteen starts with an A, so the first letter of the text is an A. What comes next?

Take that first letter, and put it at the back, as we did before. Now the second letter of the text is at the front. We have seen this rotation already, because every rotation is somewhere in the table. This one is row five. It ends in the A that we have just read, and it starts with a space.

So the second letter of the text is a space. That is the whole trick. Find the row where our letter is at the back, and the next letter of the text is at the front of that same row. But the decoder doesn't have the whole table. It has only the last column.

It can work out the first column, because the first column has the same letters in sorted order. Everything in between is gone. And in the last column, there are twelve A's. Which of them is ours?

</details>

<details markdown>
<summary>4:58 · Finding the right letter</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=298)

Look at the twelve rows that start with A. They all have the same first letter, so it is the rest of the row that decides their order. Now move the A of each row to the back. The rest of the row comes to the front, and it still decides the order. So these twelve A's stand in the same order in both columns.

Row fourteen is the third row that starts with A. So our A is the third A in the last column, and that one is at the end of row five. We have found the right row without seeing the middle of the table. Now try the next one yourself. Row five starts with a space, and it is the fifth row that does.

So which space in the last column is ours? It is the fifth one, at the end of row twenty-six. And row twenty-six starts with a B, so our text goes on with a B. Let's turn the table on its side, so that the first column runs along the top and the last column along the bottom, with every row standing upright. Now we can draw a line from each letter at the top to that very same letter at the bottom.

To read the text, follow a line down, write the letter, and go straight up to the next one. After thirty-three steps, every letter is back in its place.

</details>

<details markdown>
<summary>6:33 · Why it’s slow</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=393)

In memory, all these lines are kept in one long list, with an entry for every row. The entry for row five holds the letter at its end, which is our A, and the number twenty-six, because that is the row to visit next. In a large file, one block can have nine hundred thousand rows. A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it. On our desktop computer, one jump took about sixty clock cycles.

A processor can often hide a delay like that by starting the next piece of work early. But here, the number of the next row is inside the entry that the processor is still waiting for. So a single walk can't start its next step early. What we can do is give it fewer steps.

</details>

<details markdown>
<summary>7:28 · Rows that travel together</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=448)

Look along the bottom of the diagram. This is the last column of our sorted table. Can you find six N's standing side by side? Follow their lines back up to the top. The six N's are neighbours there too, and they're in the same order.

We can draw all six lines together as one ribbon. Now try the letter A. All twelve A's sit together at the top. Where do their lines land? At the bottom, we have three A's together, then another three, and finally six.

So we'll need three ribbons. It takes work to make a ribbon. We want enough lines in each one to make that work worthwhile. For our little example, we'll make a ribbon whenever we find three or more matching characters together along the bottom. Six lines are still on their own.

What happens to the rows where those lines land?

</details>

<details markdown>
<summary>8:30 · Which rows do we keep?</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=510)

Remember the list in memory? At the moment, there's an entry for every row. Each entry holds one letter, and the number of the row to visit next. What would a shorter list look like? Let's try a shortcut, starting at row fourteen.

Suppose we put the first nine characters together in one entry. That takes us all the way to row two. We'd still look up row fourteen to begin the hop. Then we'd look up row two to start the next one. We could skip the eight lookups in between, because we've already got all their characters.

A row that still has its own entry in the shorter list is called a kept row. We'll mark those rows in gold. So why keep row two and skip row five? They both start with a space. Look at the bottom of row five.

The letter A belongs to a group of three. That gives us a ribbon coming into row five. We can join it to the path out, and go straight through. Now look at the punctuation mark at the bottom of row two. There are only two of those marks together.

A join costs about the same however many lines are in the ribbon, and for two lines it isn't worth it. So row two keeps its own entry. In our example, we keep every row where the bottom character stands alone or comes in a pair. The starting row always gets an entry of its own, whatever is at the bottom. That leaves six stops.

Now let's see exactly what goes into the first entry.

</details>

<details markdown>
<summary>10:07 · The first return</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=607)

Let's check that shortcut. Starting at row fourteen, follow the ordinary walk, one step at a time. Watch for the first gold row we reach after we leave. We've reached row two. Look at what we've written.

It's the phrase "a banana", including the punctuation mark immediately after it. That's nine characters in all. This is our first return to a gold row. We started at fourteen and arrived at two. Returning just means we've reached one of the gold rows again.

We call the piece of text we wrote on the way a first-return word. So the entry for row fourteen gives us two things. It holds the nine characters to write, and the number of the next row to visit, which is row two. What about the space that comes next? Which hop writes it?

The hop from row two writes that space and takes us to row thirteen. A single space can be a whole first-return word. We found that first word by taking all nine steps. If the decoder has to do that anyway, where's the saving?

</details>

<details markdown>
<summary>11:22 · Joining two ribbons</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=682)

The decoder can build several pieces of text at once. Let's see how it does that using just the two outside columns. Look at the six rows on the far right. Each ends with the letter A. If we follow a line down to one of those A's, what will we write next?

At the top of that row is the letter N. So we'll write the A and then the N. Now look at the other five rows. Every one of them gives us the same pair. We can pass straight through all six rows because none of them is a gold stop.

One ribbon brings us in, and another takes us out. We can join the two ribbons. One join has given us six shortcuts. Each shortcut writes two letters. Now look at the three rows just to the left.

They end in a space and start with the letter B. What will the next join write? A space followed by the letter B. Follow those three paths down to the B's, and straight up. They lead into the ribbon that writes the A and the N.

That ribbon has six paths. How many of the six do we need? Only three. We split the wide ribbon down the middle. We join the three paths that line up, and leave the other three for later.

Each of the three new paths now writes a space followed by the first three letters of banana.

</details>

<details markdown>
<summary>12:55 · What goes in each entry?</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=775)

Every time we join two paths, we keep the characters from both, in the order the ordinary walk would have written them. The three paths that we left for later are joined in the same way. Watch what happens when a path reaches a gold row. That's where one hop ends and the next begins. Now all six entries are ready.

It took fourteen joins, and we never had to follow the walk to make them. Let's check the entry for our starting row. It gives us the nine characters we found earlier, and it sends us to row two. Both answers agree with the ordinary walk. This way of building a shorter walk is called first-return induction.

There is a mathematical proof that a join never changes what the walk writes, or where it goes next. A program called Lean has checked that proof. It is about the method, and not about every line of the decoder.

</details>

<details markdown>
<summary>14:06 · Six hops</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=846)

Let's read our text using just the six gold rows. The first hop starts at row fourteen and takes us to row two. The second writes a single space. Now follow the remaining four hops. Watch for the count that bzip2 wrote when it shortened the exclamation marks.

There's the count. It tells us to write two more exclamation marks. That gives us all six, and our original text is back. The ordinary walk took thirty-three steps. We did some work in advance, making fourteen joins.

Then the walk itself took just six hops.

</details>

<details markdown>
<summary>14:53 · A block from Wikidata</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=893)

How much of the walk can we save on a much larger block? This is one block from a Wikidata file. It has nearly nine hundred thousand rows. As before, gold marks the rows that keep their own entries. For the banana example, we made ribbons as soon as we found three matching characters together.

We chose three so we could see the method at work. For real files, mibz2 asks for more. It only makes a ribbon where at least seventeen matching characters stand together. With that rule, our little example wouldn't have had any ribbons at all. But in this block, about nine out of every ten rows belong to ribbons.

That leaves just one in ten as a separate stop. So the walk goes from nearly nine hundred thousand steps to about ninety thousand hops. It took about eleven thousand joins to prepare those hops. A single join can help thousands of paths at once when the ribbons are wide enough. Each hop can still leave the processor waiting for the next row.

But a walk doesn't have to begin at the start of the text. It can set off from any gold row, and write a different piece of the text from there. So on this block, one thread takes turns with twelve walks. While one of them waits for a reply from memory, the others can move ahead. At the end, their pieces are put in the right order.

</details>

<details markdown>
<summary>16:26 · Where does the time go?</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=986)

On the Wikidata block, the shorter walk needs about a tenth as many steps. Does that make the whole decoder ten times faster? No. The decoder still has to unpack the data and check the result. And there's a cost to building the shorter walk in the first place.

This bar shows where one thread spent its time decoding the Wikidata file. Find the part where it prepares the shortcuts. Now compare it with the time spent following the hops and writing the text. On this test, preparing the shortcuts actually took a little longer than using them. Even so, it was worth it.

When mibz2 first began to use this method, it decoded the Wikidata file seven to eleven percent faster, on eight threads or more. So when is it worth doing? On Wikidata, long runs let each join help many paths. In ordinary prose, the runs are often much shorter. Too many rows would still need their own entries.

In that case, mibz2 can visit every row and overlap the waits by following several paths at once. It chooses how to handle each block for you.

</details>

<details markdown>
<summary>17:45 · Three ways to call it</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=1065)

What you do choose is how to hand over the file. A large file has many blocks, and several threads can share them, once they know where each block starts. We'll compare three of mibz2's calls, which are the parallel reader, the in-memory reader, and decode parallel. The parallel reader is made for a stream, where the file arrives piece by piece. The letters in a block are stored as codes of different lengths, and nothing marks where one ends.

You have to read one code to find the next. In this call, a single thread reads through the codes of every block, one after another. That way it knows exactly where each block ends, and it hands the blocks to the other threads. More threads help until all of them are waiting for that one. On our ten-core computer, that happened at about eight threads, with a little under six gigabytes of text a second.

The in-memory reader is made for a compressed file that is already in memory as a whole. Every block begins with the same mark, so all the threads can search for those marks at the same time, and then each one reads its own blocks. Nobody has to wait for a single reader. mibz2 does this on Linux, with an Intel or AMD processor that has, as a rule, at least eight cores. Elsewhere, this call works like the first one.

On our computer, with ten threads, it reached nearly eight gigabytes a second, and then all ten cores were busy.

</details>

<details markdown>
<summary>19:26 · Choosing a call</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=1166)

Both of these readers give you the text piece by piece, and they use the same few pieces of memory again and again. The third call, decode parallel, gives you the whole text in one piece. For that it needs new memory for the whole text, and preparing new memory takes time. It ran at about six gigabytes a second, and nothing comes back until everything is done. So if your file arrives as a stream, use the parallel reader.

If the whole file is already in memory, use the in-memory reader. And if it is in memory and you need the whole text at once, use decode parallel. These speeds are for Wikidata. Ordinary written text is several times slower, so do measure with your own files.

</details>

<details markdown>
<summary>20:18 · Fewer steps</summary>

[Watch this chapter](https://youtu.be/0XoUkFxZjSo?t=1218)

Remember the first nine characters of our little text? The ordinary walk needed nine steps to write them. With the shorter list, one hop wrote all nine and left us in exactly the same place, ready to write the space. That's what mibz2 gains when long runs let it join many paths at once. We get every character back, with fewer trips to memory to find out what comes next.

</details>

---

**Sources:**

- Where the film's figures come from, and where its pictures are simpler than the program: [evidence](https://github.com/lmmx/mibz2/blob/29ce1ebc8/research/explainer-film/EVIDENCE.md) and [every number on screen](https://github.com/lmmx/mibz2/blob/29ce1ebc8/research/explainer-film/FIGURES.md).
- The program that draws the film: [`research/explainer-film/`](https://github.com/lmmx/mibz2/tree/29ce1ebc8/research/explainer-film).
- The later speeds: [the 0.5.38 readback](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-26-release-0-5-38-history-readback.md) and [the film's page](../concepts/film.md#three-ways).
