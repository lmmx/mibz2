# 20:57 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 20:45 message (the decisive inequality, grammar emission against the LF walk, single-entry-class flags).*

---

**The decisive number is the remaining worker time per decoded byte after acquisition.** T60 supplies the emission events. T69 prices them at ten-worker concurrency and compares their cost with that remaining time. No positive copied fraction is universally necessary for 10 GB/s. A block with no ordinary copies can pass through cheap fills or fast spelling. A block copied almost entirely from cold sources can miss.

## 1. The break-even inequality

Let \(n\) be encoded rows, \(N\) decoded bytes, and \(u=n/N\). Ten fully occupied workers at 10 GB/s have **1.00 worker-ns per decoded byte**. The quoted 605 core-ms remaining for 838.8 MB gives **0.721 worker-ns per decoded byte after entropy**. Per encoded row that allowance is \(0.721/u\). The BWT run density determines \(W/n\), while the RLE1 expansion determines \(u\).

Let \(x\) and \(y\) be the fractions of decoded bytes emitted by ordinary copies and fills. Let \(k\) and \(f\) be their measured **total event costs divided by their respective byte counts**, including setup. This weights a 512-byte copy eight times as heavily as a 64-byte copy when computing a per-byte rate. Write \(a\) for entropy, acquisition, round barriers, retained-rule costs and planning, all divided by \(N\). At the stated density, acquisition contributes
\[
\frac{c_b W}{N}
\simeq .072[1+\ln(1/.072)]\,c\,u\,c_b
=0.2614\,c\,u\,c_b.
\]

The target inequality is
\[
\boxed{\quad a+\sigma(1-x-y)+kx+fy\le 1.00\quad}
\]
in worker-ns per decoded byte. Equivalently, the emitter must earn a saving of
\[
x(\sigma-k)+y(\sigma-f)\ \ge\ a+\sigma-1.00
\]
against spelling everything. **This saving is the scalar I would take from T60 and T69 together.**

Holding \(a,y,k,f,\sigma\) fixed, with \(\sigma>k\), the conditional minimum ordinary-copy fraction is
\[
x_*=\max\!\left(0,\frac{a+\sigma-1.00-y(\sigma-f)}{\sigma-k}\right).
\]
If \(x_*>1-y\), the measured cell cannot reach the target with that cost mix. If \(k\ge\sigma\), increasing ordinary-copy coverage offers no per-byte saving at those prices. Changing the threshold or the induction policy can change *all* of \(x,y,k,f,a\), which is why \(x\) at \(L=64\) alone cannot decide it.

There is an earlier stop test. Even with free emission and zero barrier cost, the quoted post-entropy budget requires
\[
c_b\le\frac{0.721}{0.2614\,c\,u}
=\frac{2.76}{c\,u}\ \text{ns per band operation}.
\]
On the held-out blocks, use **measured \(W\)** directly: subtract the measured acquisition time from 605 core-ms. What remains is the allowance for planning and emission. The final check is the fully paid **83.88 ms wall time** for 838.8 MB. Corpus accounting should use total time divided by total decoded bytes, with worker idle time and any separately clocking scanner included.

## 2. When grammar emission beats the LF walk

Let \(w\) be the measured cost of the **walk plus RLE1 and output stores**, per decoded byte. Let \(\delta\) be the grammar route’s extra construction, retention and planning time relative to the walk route, also per decoded byte. Grammar emission wins exactly when
\[
\boxed{\quad x(\sigma-k)+y(\sigma-f)>\sigma+\delta-w.\quad}
\]

**Common acquisition cancels.** If both routes execute the same guarded rounds and obtain the same cuts, their shared \(c_bW+c_rR\) drops out of this comparison. If emission-aware choices change \(W\), or only the grammar route retains and processes the rule table, the difference belongs in \(\delta\). Acquisition can therefore cancel from the *choice of emitter* while still deciding whether either emitter reaches 10 GB/s.

The walk denominator matters here. A raw LF walk makes \(n\) visits, giving a load term of \(4u\) ns per decoded byte at 4 ns per visit, or \(0.4u\) at an achieved 0.4 ns per visit. A residual walk uses its actual visit count. Ten interleaved seeds make 0.4 ns a latency-hiding target; the reciprocal throughput with ten active workers is the price T69 needs. For perspective, at \(u=1\), even an achieved 0.4 ns leaves only **0.321 ns per decoded byte** of the quoted post-entropy budget for acquisition, RLE1, stores and everything else.

## 3. A five-bit certificate for exact ordinary-entry credit

The proposed predecessor-byte test misses a count byte. A small canonical encoded block demonstrates the failure **inside one initial BWT band**:
\[
a\,h\,d\,b\,a^4\,h\,d\,c,
\]
with distinct bytes and \(h=7\). Both \(h\)'s follow \(a\). Both precede \(d\), so the \(d\)-bucket in the BWT consists of the two \(h\)'s together. The first \(h\) emits literal 7. The second emits seven copies of \(a\). The distinction is whether four equal literals have put the decoder into its pending-count state. [go.dev](https://go.dev/src/compress/bzip2/bzip2.go?s=565%3A592\&utm_source=chatgpt.com)

The existing band action gives a cheap sufficient test. For a token \(V\) starting with byte \(x\), define
\[
O_x=\{\mathrm{reset}\}\ \cup\
\{(p,j):p\ne x,\ 1\le j\le3\}.
\]
Every state in \(O_x\) emits literal \(x\) and reaches the same state \((x,1)\) immediately afterward. Thus all of them give **one effective ordinary entry key** for \(V\), even if their raw entering states differ.

For each text-forward predecessor band \(P\), compute its possible exits \(\delta_P(Q)\) from the finite action already carried. After a nonempty \(P\), these fit in five bits: reset and phases 1 through 4 of its last byte. Phase 4 means pending. The certificate is
\[
\boxed{\qquad \delta_P(Q)\subseteq O_x
\quad\text{for every incoming }P\to V.\qquad}
\]
Use reset at the primary boundary. Passing makes the ordinary credit exact for ordinary-normalised keys. Failure leaves open the possibility that every *realised* occurrence is ordinary.

There are two ways to get more out of that flag:

- **Certify occurrence mass.** For a proposed pair \(AB\), overlay its outgoing pair interval in \(A\)'s chart with the incoming predecessor intervals. The resulting \(P,A,B\) triples occupy at most \(3d_t-2\) intervals across the exchange. Their widths can be accumulated in linear work. If \(o\) occurrences are proved ordinary, they already earn at least \((o-1)_+\Delta_{\rm ordinary}\) for a fresh rule. One exceptional predecessor need not discard the credit for an entire wide atom.
- **Bound what the simple byte test misses.** A physical start is ordinary-certified whenever its first byte differs from its predecessor and the four preceding encoded bytes are not all equal. Consequently the uncertified starts lie among equal-adjacent-byte seams and exits from homogeneous encoded runs of length at least four, with block start handled by reset. At any fixed tokenisation their count is at most \(E_2+H\), where \(E_2\) is the number of equal-byte seams and \(H\) the number of those long runs. This is a bound on occurrences. T68 can measure the more relevant quantity, **how much threshold-crossing credit remains uncertain**.

One adjustment to T67 follows. Apply the acquisition score threshold and band budget first, then use \(\lambda\)-weighted credit to choose among admissible proposals. Maximising the combined score without that independent check could let emission credit pay for a failed acquisition guard. The credit preserves linear scan work; T69 should price its instructions and any change it induces in \(W\). That keeps all three measurements aligned with the same verdict: worker time saved on the fully paid block.