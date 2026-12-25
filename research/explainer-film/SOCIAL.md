# The film on Twitter and Bluesky

A thread of 17 posts, one for each chapter, each with that chapter's video from `tools/deliver.py`. Every post fits 280
characters on Twitter, where a link counts as 23, and 300 on Bluesky.

## 1. The promise

```text
📽️🍌 How bzip2 decompression works, and how mibz2 speeds it up

https://youtu.be/0XoUkFxZjSo

A visual explainer on the fast decompression library I’ve been working on lately, and how it inverts the Burrows-Wheeler transform using first-return induction 🧵

📖 https://lmmx.github.io/mibz2/concepts/film/
```

## 2. Sorting the rotations

```text
One of the most beautiful ideas in data compression is the Burrows–Wheeler transform (BWT).

Imagine writing out every rotation of a string, sorting them alphabetically, then throwing away all but the last column.

With just one extra integer, the whole thing is reversible.

2/17
```

## 3. Packing the last column

```text
Why go to all that trouble rearranging the letters?

Well, now we have lots of identical letters sitting next to each other, which makes life considerably easier for the compression algorithm.

Enter move-to-front encoding.

3/17
```

## 4. What comes next?

```text
OK, so we’ve got all the right letters, in entirely the wrong order.

How on earth do we get the original text back?

There’s a lovely little observation about the relationship between the first and last columns of our imaginary square.

4/17
```

## 5. Finding the right letter

```text
The third A in the first column is the third A in the last column.

This seemingly innocuous fact is enough to reconstruct the entire text, one letter at a time.

This is where the magic of the inverse BWT happens.

5/17
```

## 6. Why it’s slow

```text
Unfortunately, we’ve just constructed something modern CPUs are particularly bad at.

A long chain of dependent memory accesses, where the address of the next thing you need is inside the thing you’re still waiting for.

A classic pointer-chasing problem.

6/17
```

## 7. Rows that travel together

```text
This is where mibz2 starts doing something interesting.

If you draw out all those memory accesses, a rather conspicuous geometric structure emerges.

Whole groups of neighbouring rows travel together. We can represent each group as a single ribbon.

7/17
```

## 8. Which rows do we keep?

```text
What if we could skip most of the lookups altogether?

We’d still recover every character, but only some of the rows would need their own entry in the new, much smaller lookup table.

These are the rows we’re going to colour gold.

8/17
```

## 9. The first return

```text
A little excursion into dynamical systems.

If we start at a gold row and follow the ordinary walk until we next encounter a gold row, the sequence of characters we’ve written is called a first-return word.

What if we could calculate these in advance?

9/17
```

## 10. Joining two ribbons

```text
Here’s the crux of the algorithm.

By joining two ribbons together, we can construct shortcuts for many different positions in the text simultaneously.

The wider the ribbons, the more work we can save with a single operation.

10/17
```

## 11. What goes in each entry?

```text
This is called first-return induction.

There’s also a machine-checked proof in Lean that the mathematical model of these joins preserves both the text we write and where we end up.

A particularly satisfying application of formal verification.

11/17
```

## 12. Six hops

```text
And there we have it 🍌

With 14 preparatory joins, we’ve turned a walk of 33 dependent steps into just 6 hops.

Every character accounted for, right down to the six exclamation marks.

But what does this look like on real data?

12/17
```

## 13. A block from Wikidata

```text
Here’s a real block from a Wikidata dump.

899,931 steps
11,215 preparatory joins
89,874 remaining hops

We’ve eliminated 90% of the steps in the walk.

And we can interleave twelve walks on a single thread to overlap the remaining memory latencies.

13/17
```

## 14. Where does the time go?

```text
So is decompression now 10× faster?

Sadly, Amdahl’s law would like a word.

When I first introduced this algorithm, it sped up end-to-end Wikidata decompression by 7–11% on eight or more threads.

Here’s where the rest of the time goes.

14/17
```

## 15. Three ways to call it

```text
There’s another interesting source of parallelism in bzip2.

Individual blocks can be decompressed independently, but first you have to find where they begin and end.

Whether you have a stream or a memory-mapped file makes quite a difference here.

15/17
```

## 16. Choosing a call

```text
On my 10-core desktop, mibz2 gets through nearly 8 GB/s of decompressed Wikidata JSON with the in-memory reader.

The choice of API matters quite a bit, as does the compressibility of your data.

Here’s a little guide to choosing between them.

16/17
```

## 17. Fewer steps

```text
And that’s how mibz2 works!

It’s been a rather lovely intersection of combinatorics on words, computer architecture, formal verification and systems programming.

Available for Rust and Python 🦀🐍

https://github.com/lmmx/mibz2

17/17 🍌
```
