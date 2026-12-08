# Kanigowski et al. (2016): Multiple mixing and parabolic divergence in smooth area-preserving flows on higher genus surfaces

*Verbatim ChatGPT explanation from a separate literature-research chat on 8 December 2026, in response to the owner's question about the paper in the context of developing software for Rauzy–Veech induction. The prose, equations, tables and code are preserved as received; interactive diagrams are represented by static descriptions and their original captions. Chat citation widgets are replaced with links to the paper. This is an archived explanation, not a separately verified mathematical result or a claim that the continuous-flow theorems apply directly to finite BWT exchanges.*

---

The paper is particularly interesting from a computational perspective because it uses **Rauzy–Veech induction as a multiscale analysis of a continuous dynamical system**, rather than simply as a way of studying interval exchange transformations.

Kanigowski, Kułaga-Przymus and Ulcigrai connect several areas of mathematics:

- Interval exchange transformations (IETs)
- Rauzy–Veech induction and renormalisation
- Translation surfaces and locally Hamiltonian flows
- Ergodic theory and multiple mixing
- Parabolic divergence and Ratner properties

The paper was originally submitted in June 2016; I'm using the revised May 2017 version of [arXiv:1606.09189](https://arxiv.org/abs/1606.09189).

## 1. What are they trying to prove?

The central question is whether a dynamical system that is mixing is necessarily mixing of all orders.

Imagine introducing two different dyes into an incompressible fluid circulating on a surface. Over time, their distributions might become statistically independent of their original locations.

Ordinary mixing means:

$$
\lim_{t\to\infty}\mu(A\cap\varphi_t(B))
=\mu(A)\mu(B).
$$

But what about three observations, separated by large periods of time?

$$
\begin{aligned}
&\mu(A\cap\varphi_t(B)\cap\varphi_{t+s}(C))\\
&\quad\longrightarrow\mu(A)\mu(B)\mu(C)
\end{aligned}
$$

as both $t$ and $s$ tend to infinity.

This is mixing of order three. The concept extends to arbitrarily many observations.

The authors establish that, within the class of typical smooth locally Hamiltonian flows considered in the paper, mixing on a minimal component implies mixing of all orders. This is a positive answer to Rokhlin's multiple mixing question within that particular class of systems, rather than a solution to the general problem. ([Paper](https://arxiv.org/pdf/1606.09189))

## 2. The surfaces in your images

The first five diagrams you extracted describe the geometric systems the authors are studying.

> *Figure description:* Four schematic panels depict a centre enclosed by a saddle loop and nested periodic trajectories, a simple saddle with four separatrices, a multi-saddle with six separatrices, and a cylinder foliated by closed trajectories.

**Centre and periodic island**

Closed trajectories surround a fixed point.

**Simple saddle**

Nearby trajectories slow down as they approach the fixed point.

**Multi-saddle**

A degenerate fixed point with more than four separatrices.

**Periodic cylinder**

A continuous family of closed trajectories.

The important distinction is between **periodic components**, where trajectories repeat, and **minimal components**, where regular trajectories explore an entire region densely.

The paper concerns the statistical behaviour of the minimal components. The presence of saddle points, and the time trajectories spend near them, is crucial.

## 3. Turning a surface into an interval exchange transformation

This is where the problem becomes especially relevant to software.

Instead of simulating a continuous vector field on a complicated surface, take a transverse segment and record where each trajectory next intersects it.

> *Figure description:* A curved trajectory on a two-handled surface leaves a transverse line segment at $x$ and intersects it again at $T(x)$.

A schematic trajectory leaving the section at x and returning at T(x).

> *Figure description:* Four coloured intervals A, B, C and D, ordered ABCD on the top row and CDAB on the bottom row, are connected to their translated positions. Their individual widths are preserved.

The resulting one-dimensional map exchanges intervals by translation, without stretching them.

An IET is described by two pieces of information:

$$
T=(\pi,\lambda),
$$

where $\pi$ describes the combinatorial ordering of intervals and $\lambda$ contains their lengths.

However, there is a problem. The IET tells you **where** a trajectory returns, but not **when**.

The missing information is a function

$$
f:I\to\mathbb R_{>0},
$$

called the roof function, which records the time required to return.

The pair $(T,f)$ therefore encodes the dynamics of the original continuous system in a much more computationally manageable form.

## 4. Why logarithmic singularities matter

Imagine two particles moving past a saddle point. One passes relatively close to it; the other passes extremely close.

Although their initial positions are almost identical, their travel times can become substantially different.

A simple saddle produces a logarithmic slowdown, which can be modelled locally by

$$
f(x)\sim-C\log|x-a|,
$$

where $a$ is the location of the singularity.

### Logarithmic slowdown near a saddle

> *Interactive figure description:* A plot of $-\log x$ against distance $x$ from the singularity, with return time on the vertical axis. The curve increases without bound towards zero distance. A slider sets proximity to the singularity from further away to closer, using $x=10^{-d}$ for $0.1\le d\le4$; the initial value is $d=2$, giving proximity 0.0100 and logarithmic contribution to return time 4.6052.

Logarithmic contribution to return time, −log(x)

The crucial word in the paper is **asymmetric**.

Each exchanged interval has coefficients describing the logarithmic slowdown near its left and right endpoints:

$$
C^+_\alpha,\qquad C^-_\alpha.
$$

Summing these coefficients gives

$$
C^+=\sum_\alpha C^+_\alpha,
\qquad
C^-=\sum_\alpha C^-_\alpha.
$$

The asymmetry condition is

$$
\boxed{C^+\neq C^-}
$$

Without this asymmetry, the leading contributions to shearing can cancel. With it, there is a systematic imbalance that generates the shearing needed for the authors' argument. See Definition 2.1 on page 10. ([Paper](https://arxiv.org/pdf/1606.09189))

## 5. Where Rauzy–Veech induction comes in

This is probably the most directly relevant section for your software.

Rauzy–Veech induction is essentially a multidimensional generalisation of the Euclidean algorithm and continued fraction expansion.

For two intervals, it is closely related to ordinary continued fractions. For more intervals, it encodes a considerably richer dynamical structure.

At every iteration, you compare the rightmost intervals in the two permutations, determine a winner and loser, shorten the winner and update the permutation.

Here is an interactive example of a single Rauzy move.

### Rauzy–Veech induction

> *Interactive figure description:* Step 0 of 1 displays the top permutation A (4), B (2), C (6) and bottom permutation C (6), B (2), A (4). Performing induction switches to step 1 of 1 with top A (4), B (2), C (2) and bottom C (2), A (4), B (2); the removed part has length 4. Reset returns to the original state.

**C wins, A loses.**

The rightmost top interval has length 6, compared with 4 on the bottom. Subtract 4 from the length of C.

**First return map on the smaller interval**

C now has length 2. A has moved immediately after C in the bottom permutation. The new total length is 8 rather than 12.

Illustrative integer-length example for a single move, without normalisation.

The important idea is that each induced transformation represents the first return map of the previous system to a smaller interval.

$$
I^{(0)}\supset I^{(1)}
\supset I^{(2)}\supset\cdots
$$

Consequently, you are not merely generating new permutations. You are recursively encoding the long-term behaviour of the original transformation.

### The Rauzy–Veech matrices

Every induction step has an associated integer matrix $B_n$.

With the paper's matrix convention, the unnormalised length vectors satisfy

$$
\lambda^{(n+1)}=B_n^{-1}\lambda^{(n)}.
$$

For the interactive example above, using the alphabet order $A,B,C$,

$$
B_0=
\begin{pmatrix}
1&0&0\\
0&1&0\\
1&0&1
\end{pmatrix}.
$$

The cumulative product is

$$
B^{(n)}=B_0B_1\cdots B_{n-1}.
$$

These matrices contain information about how often trajectories visit the original intervals before returning to the induced interval.

This is what makes the cocycle so powerful: it records the combinatorial history of induction in an algebraic object.

### Rohlin towers

The authors use the accumulated matrices to construct towers representing orbit segments.

> *Figure description:* Three towers A, B and C of heights 4, 6 and 5 respectively. Each tower consists of a base interval and successive images under $T$, with an upward arrow indicating the direction of iteration.

Illustrative Rohlin towers. Each iteration moves a point up one level until it returns to the inducing interval.

The height vector is particularly easy to calculate:

$$
h^{(n)}=(B^{(n)})^\mathsf{T}\mathbf 1.
$$

In other words, tower heights are the column sums of the cumulative visitation matrix.

A useful invariant for an implementation is

$$
\sum_\alpha
\lambda_\alpha^{(n)}h_\alpha^{(n)}
=|I^{(0)}|.
$$

If your original interval has unit length, this equals one, provided you retain the unnormalised induced lengths.

The paper develops this representation in Section 2.5. ([Paper](https://arxiv.org/pdf/1606.09189))

## 6. The paper's new contribution: the Ratner Diophantine condition

This is where the authors go beyond standard Rauzy–Veech theory.

Not all induction stages are equally useful. Some produce extremely narrow intervals or vastly different tower heights.

> *Figure description:* Two groups of three Rohlin towers. The balanced group has comparable widths and heights (5, 4, 5), whereas the unbalanced group has heights 2, 10, 2 and a very narrow central tower.

**Balanced induction**

Comparable widths and heights.

**Unbalanced induction**

Disproportionate widths and heights.

They select a subsequence of induction times

$$
n_1,n_2,n_3,\ldots
$$

with suitable balance and positivity properties.

Balance requires, for some fixed $\nu>1$,

$$
\frac{\max_\alpha\lambda_\alpha^{(n)}}
{\min_\alpha\lambda_\alpha^{(n)}}\leq\nu
$$

and

$$
\frac{\max_\alpha h_\alpha^{(n)}}
{\min_\alpha h_\alpha^{(n)}}\leq\nu.
$$

Positivity concerns the matrices accumulated between selected stages: every entry must be strictly positive between the appropriate positive induction times.

They then introduce two quantities:

$$
A_\ell=B^{(n_\ell,n_{\ell+1})},
$$

$$
q_\ell=\max_\alpha h_\alpha^{(n_\ell)}.
$$

Here $A_\ell$ measures the induction between selected stages, while $q_\ell$ measures the largest return time at a stage.

The new Ratner Diophantine condition, in addition to the earlier Mixing DC, requires the convergence of a series of the form

$$
\sum_{\substack{\ell\geq1:\\
\prod_{j=0}^{L}\|A_{\ell+j}\|>\ell^\xi}}
\frac{1}{(\log q_\ell)^\eta}
<\infty.
$$

Intuitively, unusually large matrix growth is permitted, but the exceptional stages must be sufficiently sparse in this weighted sense.

What is remarkable is that they prove this condition holds for almost every IET, with suitable parameters. This is Proposition 3.6. ([Paper](https://arxiv.org/pdf/1606.09189))

In programming terms, imagine that your induction engine occasionally encounters particularly extreme stretches of computation. The theorem does not require such stretches never to occur. It establishes enough statistical control over their occurrence for the overall mathematical argument to work.

## 7. How nearby trajectories diverge

This is the analytical heart of the paper.

After $r$ iterations of the IET, the elapsed physical time is given by a Birkhoff sum:

$$
S_rf(x)=\sum_{k=0}^{r-1}f(T^kx).
$$

Consider two nearby starting points,

$$
y=x+\delta.
$$

While they follow the same sequence of exchanged intervals, their horizontal separation is unchanged because an IET acts by translation.

Their accumulated return times, however, become different.

Using a first-order approximation,

$$
S_rf(y)-S_rf(x)
\approx\delta S_r(f')(x).
$$

The authors obtain estimates whose leading term, under appropriate orbit conditions, is

$$
S_r(f')(x)\approx(C^--C^+)r\log r.
$$

Therefore the temporal separation behaves approximately as

$$
\boxed{
\Delta t_r\approx
\delta(C^--C^+)r\log r
}
$$

See Lemma 4.6 on page 28. ([Paper](https://arxiv.org/pdf/1606.09189))

### Illustrative growth of temporal separation

Using Δt = δr log(r), with unit asymmetry

> *Interactive figure description:* The graph of temporal separation $\delta r\log r$ against IET iterations $r$, from 1 to 1,000. The slider sets the initial separation $\delta=10^{-e}$, with integer $e$ between 2 and 6. At the default $e=3$, the initial separation is 0.001000 and the separation after 1,000 iterations is 6.90776.

Theoretical leading-term model, not a numerical simulation of a specific IET. The vertical axis rescales as δ changes.

This is very different from exponential sensitivity to initial conditions.

| Dynamical behaviour | Typical divergence model |
|---|---|
| Linear | $t$ |
| Parabolic | Polynomial or related slow growth |
| This paper's leading shearing term | $r\log r$ |
| Hyperbolic | $e^{ct}$ |

These flows can exhibit strong statistical mixing without the familiar exponential divergence associated with hyperbolic chaos.

## 8. The switchable Ratner property

The logarithmic singularities introduce a complication: if two trajectories pass too close to a saddle, the controlled shearing estimates can break down.

The authors' solution is rather elegant.

Instead of demanding controlled divergence in the forward direction, they allow themselves to examine either the future or the past.

> *Figure description:* Two nearby points in the centre of a diagram have trajectories extending both backwards and forwards in time. Their paths separate sharply in the future, near a marked singularity, but remain comparatively close in the past, which is labelled Controlled divergence.

Conceptual illustration: when forward divergence is disrupted, the backward direction can provide the necessary control.

This explains the last four diagrams you originally extracted.

They form part of the proof of Proposition 5.1, which controls the proximity of orbits to interval endpoints.

Writing $E$ for the set of interval endpoints, the result provides a lower bound of the form

$$
\frac{c}{q_{\ell+L}}
$$

for either

$$
\min_{0\leq i<q_\ell}d(T^ix,E)
$$

or

$$
\min_{-q_\ell\leq i<0}d(T^ix,E).
$$

Under the proposition's hypotheses, and away from the boundary of the ambient interval, at least one direction satisfies the required estimate at sufficiently large selected scales. ([Paper](https://arxiv.org/pdf/1606.09189))

The switchable Ratner property ultimately means that nearby trajectories can be approximately realigned by a nonzero temporal shift, specifically $+1$ or $-1$ in the paper's SR-property, and remain approximately aligned for most of a substantial time window, in one of the two time directions.

Combined with existing mixing results and rigidity results concerning joinings, this gives mixing of all orders.

## 9. How the entire proof fits together

~~~mermaid
flowchart TD
    A["Smooth area-preserving surface flow<br/>Geometry and saddle points"]
    B["Special flow over an IET<br/>Permutation, lengths and logarithmic roof function"]
    C["Rauzy–Veech induction<br/>Visitation matrices and Rohlin towers"]
    D["Ratner Diophantine condition<br/>Control over exceptional induction stages"]
    E["Birkhoff sum estimates<br/>Controlled shearing at the scale r log r"]
    F["Switchable Ratner property<br/>Temporal realignment and joining rigidity"]
    G["Mixing of all orders<br/>Using the previously established ordinary mixing result"]
    A --> B --> C --> D --> E --> F --> G
~~~

## 10. What I would implement in software

If you are developing software around Rauzy–Veech induction, the paper suggests some interesting extensions beyond simply calculating the next permutation.

These are my proposed computational applications of the mathematics, rather than algorithms explicitly supplied by the authors.

| Feature | Mathematical purpose |
|---|---|
| Rauzy path recorder | Store the combinatorial history of induction |
| Integer matrix cocycle | Track visitation counts and return times |
| Rohlin tower visualiser | Represent increasingly long orbit segments |
| Balanced-time detector | Identify stages with comparable heights and widths |
| Positive matrix acceleration | Group moves into meaningful induction blocks |
| Diophantine diagnostics | Analyse exceptional matrix growth |
| Singularity proximity tracker | Compare forward and backward orbits |
| Special flow simulator | Introduce continuous time through roof functions |
| Birkhoff sum analyser | Investigate logarithmic shearing |
| Mixing analyser | Numerically investigate higher-order correlations |

### A possible software architecture

~~~typescript
interface IntervalExchange {
    top: string[];
    bottom: string[];
    lengths: number[];
}

interface RauzyState {
    iet: IntervalExchange;
    step: number;
    cocycle: bigint[][];
    heights: bigint[];
    scale: number;
    winner: string;
    loser: string;
}

interface InductionDiagnostics {
    lengthBalance: number;
    heightBalance: number;
    positiveBlock: boolean;
    logMatrixNorm: number;
    logMaxReturnTime: number;
}

interface SpecialFlow {
    base: IntervalExchange;
    roof: (x: number) => number;
    roofDerivative: (x: number) => number;
    singularities: number[];
}
~~~

I would keep the continuous-time flow separate from the induction engine. That way, the same IET and its Rauzy–Veech history could be used to investigate multiple roof functions without recalculating the entire combinatorial structure.

There are some important numerical considerations, too:

- Use arbitrary-precision integers for the visitation matrices, since they can grow extremely quickly.
- Use high-precision arithmetic for lengths when studying deep induction.
- Retain the accumulated normalisation scale.
- Avoid explicitly inverting the cumulative integer matrix when the elementary subtraction operations suffice.
- Distinguish between matrix growth per raw Rauzy move and per accelerated induction step.
- Do not interpret a finite numerical experiment as proof of a Diophantine condition involving an infinite series.

In particular, sampling ordinary rational floating-point lengths is not equivalent to sampling mathematically generic real lengths. Exact rational IETs can eventually encounter a tie and terminate induction.

## 11. Which sections I would focus on

You probably do not need to read all 43 pages in sequence.

| Section | Printed pages | Relevance to your software |
|---|---:|---|
| 2.2 — Special flows over IETs | 9–10 | High |
| 2.3 — Logarithmic singularities | 10–11 | High |
| 2.5 — Rauzy–Veech induction | 12–14 | Very high |
| 2.6 — Accelerations | 15–16 | Very high |
| 2.7 — Positivity and balance | 16–17 | Very high |
| 3.1–3.2 — Diophantine conditions | 18–19 | Very high |
| 3.3–3.4 — Measure-theoretic proofs | 20–24 | More theoretical |
| 4 — Birkhoff sums | 25–30 | High |
| 5.1 — Backward or forward control | 31–35 | High |
| A.2 — Singularity distance control | 41–42 | High |

[Read the full paper (PDF)](https://arxiv.org/pdf/1606.09189)

## Why I find this paper significant for computational dynamics

The particularly interesting aspect is that the base IET consists entirely of piecewise translations. There is no stretching within each branch.

Yet by combining this relatively simple discrete system with a singular continuous-time roof function, you can obtain a system exhibiting mixing of every order.

Rauzy–Veech induction provides the bridge between the two: it converts the combinatorial and arithmetic properties of the interval exchange into quantitative statements about the long-term behaviour of a continuous flow.

If your software currently concentrates on permutations, interval lengths, Rauzy graphs and matrix cocycles, extending it into a **laboratory for special flows and parabolic dynamics** would be a natural and mathematically substantial direction.
