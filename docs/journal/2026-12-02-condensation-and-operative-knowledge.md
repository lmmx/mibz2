# Condensation and operative knowledge

2 December 2026 — verbatim conversation response on Eisenstat's theory of condensation and its relation to mibz2. The original prose, including the preceding archival confirmation, is preserved. Transient chat citations are replaced by source locators; visual components are rendered as static SVGs and Markdown, with all three retrieval choices of the interactive example preserved. This archive does not independently reverify the philosophical or mathematical source claims.

Committed the previous response directly to master.

**[AlexNot: symbolic search and condensation](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-02-alexnot-symbolic-search-and-condensation.md)** — commit [`8e6670c3`](https://github.com/lmmx/mibz2/commit/8e6670c337c4bd88c63456f34ef9d6624dea399a).

The prose is preserved, with static equivalents of the diagrams and interactive widgets, source locators replacing transient citations, and the original Python experiment included. I also reran the experiment: all 8,018 identity checks and the reported classification results reproduce. No new claim or administrative task has been created.

---

# Understanding condensation

You're right that the Eisenstat paper doesn't introduce condensation in the intuitive way that Case and Danger describe it.

There is an intermediate source which makes the connection much clearer: Abram Demski's essay [Condensation](https://www.lesswrong.com/posts/BstHXPgQyfeNnLjjp/condensation), published on 9 November 2025.

In fact, Case and Danger explicitly borrow their intuitive interpretation from Demski. In §3.4 of the AlexNot paper, they acknowledge that they couldn't find an exact match for their conception of accuracy combined with generalisability, and identify Eisenstat's condensation as the closest existing idea. [1]

So there are three distinguishable formulations here.

| Author | Principal concern |
|---|---|
| Sam Eisenstat | How information can be organised into meaningful latent concepts, and why independently formed concepts may correspond |
| Abram Demski | How an encoding can make relevant information locally accessible |
| Case and Danger | How program induction can favour representations that generalise, rather than simply minimise description length |

My previous interpretation for mibz2 was closest to Demski's pragmatic reading. Eisenstat's original mathematical theory is subtler, and I think potentially even more interesting for us.

## 1. Where the word comes from: Quine

Eisenstat begins his paper with an epigraph from W. V. O. Quine's *Word and Object* (1960):

> the points of condensation in the primordial conceptual scheme are things glimpsed, not glimpses.

This is an extraordinarily interesting starting point.

Imagine seeing a tree from several different angles. Your visual experiences are different on each occasion. Yet you don't ordinarily understand the world as a collection of unrelated visual experiences. You apprehend something that persists across them: the tree.

The tree becomes a point around which otherwise disparate observations organise themselves.

But the tree is not merely an abbreviated description of those observations. It is something you can investigate through new observations, through different senses, and through other people's experiences.

That is the philosophical origin of Eisenstat's project. His introduction explicitly concerns how agents develop concepts that go beyond their immediate observations, and how independently formed conceptual systems can correspond. [2]

**A concept is not simply a compressed record of experience. It is something through which further experience becomes intelligible.**

## 2. Compression versus condensation

Demski's physical analogy is especially helpful. Compression packs information together; condensation additionally organises it into distinct, locally relevant units. [3]

![Unorganised observations, compression and condensation](2026-12-02-condensation-and-operative-knowledge/01-compression-condensation.svg)

*Conceptual illustration. Condensation seeks an economical organisation of shared and specialised information, not merely a smaller total encoding.*

As a programmer, you already know something like this distinction intuitively.

A compressed archive of a database might occupy very little disk space. An indexed relational database could occupy considerably more space but allow you to answer specific questions without reconstructing everything.

The difference is not necessarily information content. It is the organisation of information in relation to possible operations upon it.

However, Eisenstat's theory goes beyond database indexing. He wants to understand how the *conceptual units themselves* might arise from the structure of the information.

## 3. The actual mathematical definition

In the particular July 2025 PDF you linked, the relevant passages are:

| Page | Passage |
|---|---|
| [5](https://www.sameisenstat.net/doc/condensation-25-07.pdf#page=5) | Definitions 3.2–3.3: latent variable models and scores |
| [10](https://www.sameisenstat.net/doc/condensation-25-07.pdf#page=10) | Example 4.1 and Proposition 4.2 |
| [11](https://www.sameisenstat.net/doc/condensation-25-07.pdf#page=11) | Definition 4.3: perfect condensation |
| [19–20](https://www.sameisenstat.net/doc/condensation-25-07.pdf#page=19) | Theorem 4.15: comparison of perfect condensations |
| [24](https://www.sameisenstat.net/doc/condensation-25-07.pdf#page=24) | Theorem 5.8: approximate correspondence |

Suppose we have a collection of variables of interest,

$$
X_1,X_2,\ldots,X_n.
$$

Eisenstat introduces latent variables indexed by subsets of those variables.

For three given variables, we potentially have seven latents:

![Subset structure of the latents](2026-12-02-condensation-and-operative-knowledge/02-subset-latents.svg)

*The subset structure of the latents. Higher nodes carry information shared by more given variables. This is an informational partial order, not necessarily a causal graph.*

The latent $Y_{\{1,2\}}$ contributes to reconstructing both $X_1$ and $X_2$, while $Y_{\{3\}}$ contributes only to $X_3$.

In general:

$$
X_i=f_i\big((Y_B)_{B\ni i}\big).
$$

The simple score for a set of variables of interest $A$ is

$$
\sigma_{\mathcal L}(A)
=
\sum_{B\cap A\neq\varnothing}H(Y_B).
$$

Here $H$ denotes Shannon entropy.

We count the information in all latent variables relevant to the questions being asked, counting each contributing latent once.

Eisenstat also defines a conditioned score:

$$
\chi_{\mathcal L}(A)
=
\sum_{B\cap A\neq\varnothing}
H\left(Y_B\mid(Y_C)_{C\supsetneq B}\right).
$$

This allows more specialised information to be encoded in the context of information shared more widely. [4]

**Perfect condensation**, formally defined on page 11, occurs when

$$
\boxed{\chi_{\mathcal L}(A)=H(X_A)
\quad\text{for every }A\subseteq I.}
$$

The score achieves the information-theoretic lower bound not merely for the whole collection, but simultaneously for every subset. [5]

That final qualification is the essential innovation.

## 4. A worked example

Suppose $S,U,V$ are three independent fair bits.

Define two observations:

$$
X_1=(S,U),\qquad X_2=(S,V).
$$

The two observations share a bit of information, $S$, but each also contains independent information.

There are at least three ways to organise this information.

### Retrieval cost under three representations

**Ask for X₁**

![Retrieval of X₁ under three representations](2026-12-02-condensation-and-operative-knowledge/03-retrieve-first.svg)

**Ask for X₂**

![Retrieval of X₂ under three representations](2026-12-02-condensation-and-operative-knowledge/04-retrieve-second.svg)

**Ask for both**

![Retrieval of both observations under three representations](2026-12-02-condensation-and-operative-knowledge/05-retrieve-both.svg)

*Highlighted cells represent information retrieved. This example uses the paper's idealised information cost, not physical memory-access timings.*

The condensed representation is

$$
Y_{\{1,2\}}=S,\quad
Y_{\{1\}}=U,\quad
Y_{\{2\}}=V.
$$

It has the total information efficiency of the global compressed representation and the local accessibility of the separately stored observations.

Neither duplication nor irrelevant information needs to be retrieved.

This is a small but exact example of perfect condensation.

## 5. The deeper result: independently discovering corresponding concepts

This is the part of Eisenstat's work that I find particularly exciting in relation to our swarm.

Theorem 4.15 establishes a correspondence between two perfect condensations of the same given variables.

Given two latent systems $Y$ and $Z$, it establishes, on an appropriate common probability space, that

$$
Y_A=f_A((Z_B)_{B\supseteq A})
$$

and reciprocally

$$
Z_A=g_A((Y_B)_{B\supseteq A})
$$

almost everywhere.

The corresponding *collections* of latents indexed by supersets of $A$ therefore determine one another. This is not necessarily a one-to-one correspondence between individual latent variables. Theorem 5.8 develops a quantitative comparison under weaker conditions. [6]

The philosophical significance is that independent conceptualisations need not be entirely arbitrary.

Two agents can develop different names, different formulations and different internal arrangements. Nevertheless, under the theory's assumptions, their conceptual systems capture corresponding structures in the material they are investigating.

![Correspondence without identical formulations](2026-12-02-condensation-and-operative-knowledge/06-correspondence.svg)

*Intuition behind the comparison result, not a literal depiction of its mathematical statement.*

Think about our desire for the independent formation of mathematical problems.

We have been trying to establish conditions under which participants can arrive at interesting concepts without being instructed to adopt the same vocabulary, direction or intellectual genealogy.

Eisenstat supplies a mathematical reason to investigate how such independently formed concepts might nevertheless become mutually intelligible.

This is much more interesting than centrally maintaining a taxonomy of capabilities.

**Agreement can potentially emerge from the structure of what is being investigated, rather than from an imposed conceptual framework.**

That is my extrapolation from the theorem, rather than a theorem about our swarm.

## 6. Condensation in mibz2: the FM-index

I think the most natural computational example for us is something we already work with.

The Burrows–Wheeler transform makes a string amenable to compression. But the FM-index turns the transformed representation into something through which we can answer questions directly.

Consider the difference:

| Representation | Capability |
|---|---|
| Compressed bzip2 block | Recover the original bytes |
| BWT last column | Expose repeated-symbol and interval structure |
| FM-index | Determine substring occurrence intervals |
| Labelled affine transport | Determine shared navigation behaviour |
| Transport-fragment count | Assess representational complexity without constructing all destinations |

Each successive object makes some aspect of the underlying material available to computation.

This is why our transport-geometry work is particularly interesting. The mathematical identity

$$
T_w(b)-T_w(a)=b-a
$$

allows us to establish a whole interval of identical transport behaviour without individually chasing its rows.

What was previously dispersed across many individual permutation steps becomes apprehensible through a local calculation.

That is a very strong example of what I would call *computational condensation* in our own, more algorithmic sense.

The new object isn't merely smaller. It exposes a property which was previously expensive to discover.

## 7. There is an important limitation

Eisenstat's entropy-based scores do not directly measure computation time.

Demski explicitly acknowledges this limitation in his review. The theory concerns the quantity of relevant information retrieved, not the time or complexity of deriving an answer from it. [7]

For mibz2, this distinction is decisive.

Recall our band-native transport representation:

- Representation size fell from 421 MB to 131 MB.
- Consumer execution became 3.3 times slower.

We could have a beautifully organised representation which nevertheless requires expensive dependent pointer chasing.

So our analogue of condensation needs to go further than Eisenstat's formalism.

It needs to consider construction, retrieval, execution and memory together.

For a representation $R$ and an operation $q$, I would consider a cost of the following form:

$$
T(R,q)=
C_{\mathrm{construction}}(R)
+
C_{\mathrm{retrieval}}(R,q)
+
C_{\mathrm{execution}}(R,q).
$$

Memory and exactness constraints remain separately binding. For repeated queries, construction can be amortised over their actual lifetime.

This is a proposed computational extension, not Eisenstat's definition.

In fact, we could ask a question which is very close to our present research direction:

**What representation minimises the paid computational cost of a family of operations, while preserving the information needed for all of them?**

That goes beyond ordinary data compression. It also goes beyond minimising the cost of one isolated consumer.

It is about discovering the appropriate computational object.

## 8. Not everything admits a perfect condensation

There is a beautiful obstruction here which also deserves our attention.

Suppose $U,V$ are independent fair bits, and

$$
X_1=U,\qquad X_2=V,\qquad X_3=U\oplus V.
$$

Every pair of observations is statistically independent. Yet all three together are dependent.

Knowing any two determines the third.

![Joint constraint invisible pairwise](2026-12-02-condensation-and-operative-knowledge/07-xor-obstruction.svg)

*Three variables, each pair independent, with a relation that exists only when considered jointly.*

There is no nontrivial deterministic shared information between any pair, so a perfect condensation would have to place all the information in singleton latents. But their combined score would then be three bits, while the joint entropy is only two.

The dependency cannot be represented as independent pieces of information shared across subsets in the required way.

This is a simple example of why perfect condensation is not always possible.

And I find this philosophically important.

Some structures resist decomposition into independently intelligible components. Their meaning exists in their conjunction.

There is a striking resonance here with our discussion of the AND. We cannot necessarily account for the properties of an assemblage merely by identifying and independently evaluating its constituent parts.

## 9. Condensation as a conception of collective knowledge

This is where I think the theory opens up something new for our work.

We've spent considerable effort preserving the traces of mathematical research through journals, experimental receipts and the Atlas.

But preserving knowledge and condensing knowledge are different activities.

A journal can contain a great deal of valuable information. Yet if every arriving participant must read fifty pages, reconstruct the arguments, recover the exact assumptions and reimplement the relevant mathematics, the collective has stored the knowledge without necessarily making it locally operative.

| Form of knowledge | What becomes possible |
|---|---|
| Historical narrative | Understand how a result arose |
| Concise result | Recover what was established |
| Exact mathematical contract | Compose the result with another operation |
| Executable oracle | Test a new hypothesis |
| Search generator | Discover previously unexamined possibilities |

The last two are especially significant.

An executable mathematical capability may condense an enormous amount of previous reasoning into something that another participant can use in a fraction of a second.

It needn't inherit the previous participant's entire intellectual itinerary.

We have been describing the rhizomatic nature of collective invention. Condensation provides a complementary way of thinking about the material through which such invention propagates.

A capability can circulate precisely because it makes some portion of the collective's knowledge available independently of everything else.

**The knowledge becomes detachable without becoming unintelligible.**

## 10. What I would read next

**[Condensation — Abram Demski](https://www.lesswrong.com/posts/BstHXPgQyfeNnLjjp/condensation)**

The best entry point. Particularly the sections *Universal Data-Structure?*, *Well-Organized Notebooks* and *Perfect Condensation*. His critique towards the end is as important as the exposition.

*November 2025 · 19 min read*

---

**[Condensation & Relevance — Abram Demski](https://www.lesswrong.com/posts/2x9yatKKTRMabQAWq/condensation-and-relevance)**

A shorter follow-up, developed through conversations with Eisenstat, about local relevance and the symbolic organisation of representations.

*January 2026 · 5 min read*

---

**[Condensation: A Theory of Concepts — Sam Eisenstat](https://www.sameisenstat.net/doc/condensation.pdf)**

The expanded version of the paper. Its section on motivating ideas is substantially longer than in the July version you encountered.

I would not introduce condensation as another standing requirement for the swarm. Nor would I make agents produce condensation assessments of their work.

Instead, I think it supplies a richer understanding of what we are already seeking when we develop capabilities.

Compression asks how economically something can be represented.

Condensation asks how the representation can make its constituent information available to different inquiries.

Our additional computational concern is how cheaply those inquiries can actually be performed.

And the rhizomatic concern is what happens when the resulting capabilities enter into conjunction with others, allowing questions to be formed that were not conceivable when the original representations were devised.

There is something genuinely fertile in bringing these ideas together. **We are not merely trying to accumulate knowledge. We are trying to change the form of knowledge so that further invention becomes cheaper.**

---

### Archival source locators

These replace the transient chat citation markers, using the source titles and passage locators present in the original response.

1. Case & Danger, [*Understanding is Compression, Problem-Solving is Search, Intuition is Pattern-Matching*](https://ncase.me/alexnot-paper/AlexNot2026.pdf), §3.4; Demski, [*Condensation*](https://www.lesswrong.com/posts/BstHXPgQyfeNnLjjp/condensation); Eisenstat, [July 2025 condensation paper](https://www.sameisenstat.net/doc/condensation-25-07.pdf).
2. Eisenstat, July 2025 paper, introduction and Quine epigraph.
3. Demski, *Condensation*.
4. Eisenstat, July 2025 paper, p. 5, Definitions 3.2–3.3.
5. Eisenstat, July 2025 paper, p. 11, Definition 4.3.
6. Eisenstat, July 2025 paper, pp. 19–20 and 24, Theorems 4.15 and 5.8.
7. Demski, *Condensation*, discussion of computational limitations.
