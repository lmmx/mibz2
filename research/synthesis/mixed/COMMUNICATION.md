# A few messages cannot multiply hidden subset permutations cheaply

This lemma is the reason the names in the [physical construction](README.md)
can carry their full information cost. Logarithms are binary.

Fix a positive integer t. On d coordinates the input consists of
2t−1 permutation matrices A₁,…,A₂ₜ₋₁ and two binary vectors v,u.
Alice has the odd matrices. Bob has the even matrices and the
vectors. For the bit

    uᵀ A₂ₜ₋₁ … A₂ A₁ v       over GF(2),

**t alternating messages, Alice first, answer at the last receiver,
require Ω(d log d) bits** for bounded error below 1/2 by a constant.
In the application t is odd. For even t use the same proof, as the
receiver of the last message then holds the final query, derived
from previous announcements and that party's matrices. We will
only need odd t.

Use independent uniform inputs. Fix public and private coins to
retain the average success. It suffices to exclude deterministic
protocols of cost o(d log d) with fixed positive advantage along
any subsequence. We count a constant number of lengths as well
if messages are not padded.

## A collision estimate

Let D be a distribution on a fixed number h=1 or 2 of permutations,
of maximum point mass at most

    2^a / (d!)^h,     a = o(d log d).

For two independent draws P,P' of this tuple, let C be the sum
of the cycle counts of their h relative permutations. Given P,
the distribution of the relative tuple is also bounded by this
same multiple of uniform. A uniform permutation σ satisfies

    E d^cycles(σ) = d(d+1)…(2d−1)/d! = binom(2d−1,d) ≤ 4^d.

For the identity insert the new element either as its own cycle
or just after any previous element. Thus by concavity, for d≥2,

    E 2^C ≤ (E d^C)^(1/log d) ≤ 2^((a+2hd)/log d) = 2^o(d).

A uniform d-bit vector is fixed by a permutation with c cycles
with probability 2^(c−d), since it must be constant on each cycle.
For a distribution q write col(q)=sum of squared probabilities.
Taking h=2 and writing the two random permutations as P and Q,

    E_{uniform x,y} col( (P x,Q y) | x,y ) ≤ 2^(−2d+o(d)).

Either permutation may instead be transposed. No independence of
P and Q under D is needed.

The same conclusion with high probability holds for a random
query pair of collision probability at most 2^(−2d+o(d)),
independent of D. Here and below that conclusion is a high
probability bound on the *conditional collision*, rather than an
expectation with an uncontrolled exceptional term. Explicitly, let
the uniform expectation bound have loss b in its exponent, and
let the query collision bound have loss e. A fraction at most
2^(−e−w) of uniform pairs have conditional collision exceeding
2^(−2d+b+e+w), by Markov. Under the given queries the bad mass
is at most 2^(−w/2) by Cauchy–Schwarz. Take w=ceil(sqrt(d)).
All exponent losses stay o(d) over any fixed number of steps.

## Timing of the queries

After each of the first t−1 messages, publicly reveal the current
pair of query vectors **from the receiver**. These analytical
reveals can only help. Initially Bob holds (v,u). At step j<t,
after the sender has sent message j, let (x,y) be revealed.
The sender can now compute the next pair, privately,

    (Aⱼ x, A₂ₜ₋ⱼᵀ y).

This party is the receiver of the next ordinary message. The
matrices used are both on this party's side. For t=3 the first
message precedes the reveal of v,u, the second precedes the reveal
of A₁v,A₅ᵀu, and the third is about A₃ before seeing the resulting
query through A₂ and A₄. The sender is free to communicate
information about *any* of its inputs at each step.

Every augmented transcript prefix defines a rectangle, because
each new item is a function of one party's input and previous
items. In particular the two inputs stay conditionally independent.
The total bits including reveals are o(d log d). With probability
1−o(1), every such prefix encountered has probability at least
2^(−a) for some a=o(d log d). For example take a to be a bit bound
on the entire transcript plus d plus the logarithm of the constant
number of stopping points, by counting low-probability prefixes.
The density on each side is then at least 2^(−a) individually.
Every marginal on one or two distinct matrices on that side has
the maximum mass bound above. This includes choices correlated
arbitrarily by earlier messages.

Inductively, given the public prefix before a message, the private
query at the receiver has collision at most 2^(−2d+o(d)), except
on a set of prefixes of probability o(1). The base pair is uniform.
Sending the message leaves the receiver distribution unchanged,
by the rectangle property. For each resulting sufficiently dense
prefix the sender's two outer matrices have the required maximum
mass bound. They are independent of the receiver's query.
The collision estimate therefore applies for all but a vanishing
probability of the revealed values. Revealing those values leaves
the sender's conditional distribution unchanged. Hence the next
private query has the asserted bound conditional on the new
prefix. This proves the induction. In particular it never assumes
that input permutations remain uniform after communication.

## Last message

Condition on the augmented transcript including the last message.
Outside the same negligible exceptional set, the last receiver has
queries (x,y) of collision at most 2^(−2d+o(d)). The last sender
has a central matrix A=Aₜ with maximum point mass at most 2^a/d!,
independent of them. The remaining function is yᵀAx.

Let F(x,y)=E_A (−1)^(yᵀAx). Averaging its square over uniform x,y,
the sum over y vanishes unless Ax=A'x for independent draws A,A'.
The single-permutation estimate gives

    E_uniform F² ≤ 2^(−d+o(d)).

The receiver's final answer can use its *entire* private input.
Even then its conditional absolute correlation is at most

    E_query |F| ≤ sqrt( col(query) · sum_{x,y} F(x,y)² )
                ≤ 2^(−d/2+o(d)).

Adding back the exceptional prefixes gives vanishing advantage.
This proves the claim by contradiction. All constants can depend
on the fixed number of messages.
