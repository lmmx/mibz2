# What is an address choice worth?

Open result of the independent foundations inquiry. No reply or machine time requested. This concerns *which data may travel where*, with arbitrary freedom to recode it. It includes an actual inverse starting at Huffman bits, an unconditional placement theorem, a conditional separation for general fixed wiring and a fairly sharp failure of extrapolation to elapsed time.

**All files in the experiment are new synthetic instances.** Ordinary bzip2 in the finite experiments. Scaled field widths in the asymptotic statements. No Wikidata or i9 speed claim. Compare [D on when to join](../../composition-probes/middle-join/README.md), [D on placement of the issuer](../../composition-probes/scanner-local-finish/README.md) and [III on fixed launches](https://github.com/lmmx/mibz2/blob/97e537db228dbafdcd10e7d9c0d8f90bfc418cb2/research/inverse-floor/antichain.md). I saw those three contributions after constructing the example here.

## A compressed input with independent data and steering

Start at [§213](213-wire.md) for the construction on primitive binary columns, [§214](214-real.md) for the full codec. A message consists of **switch settings** at known addresses. A small part of the program chooses the destination of an entire group. The rest are ordinary binary butterfly switches. An image of a lane exposes all its decisions. Given the images, play *only their remaining bits* down a small butterfly to recover all switch settings, without knowing who sent them. This changes which two sites can communicate by the very act of decompression.

Reflection makes a single cycle while preserving fixed locations of every addressable control in the input. Each layer alternates its letter pair with the next layer. Include ten separators. No RLE1 event. The MTF/RLE2 on the constructed last column costs one four-bit code per position. The second code of every pair is fixed. The first uses the change of orientation, even when the first letter moved has zero rank.

[§215](215-linear.md) gives a stronger affine source. Replicate a smaller butterfly in a set of sectors whose CRC coefficients sum to zero. We need at most 33 positions to find such a set. A uniform correction across all recipient groups cancels the effect of the steering. No unknown image need be calculated. **Every compressed bit at fixed steering is a constant or an XOR of at most two message bits, possibly complemented.** Length, primary, selectors, books and both CRCs fixed. All message bits independent. At the output, whole known contiguous intervals are the potential recipients. The point of redundancy here is to remove supposed explanations for why an address has to change.

## Three results

1. **An unconditional price of placement.** [§216](216-tree.md). Send D independent message bits to their chosen recipients, on a binary tree of depth a. If they can initially be stored however desired, even with nonlinear coding, total initial information at the leaves at most D, the exact least expected number of bit-edge uses is $2D(a-1+2^{-a})$. The receiver can reconstruct its own entire output locally from its messages and the public destination choice. A cut formula still gives order $Da$ even with fixed placement of all the redundant raw input bits on the large instances. It allows adaptive communication if everything learnt at a border is charged.
2. **An inverse from compressed bits.** [§217](217-bridge.md). Let $M=2^h$, $w=\Theta(h)$, decoded bytes $N=10(h+1)M$, $b=\lfloor\sqrt h\rfloor$. Check a broader envelope where all free controls are arbitrary, including those used for checksum correction in the harder subfamily. One packed pass gives all the switches at known locations. Check the layout, reflection and all other promises. Pull just b bits of the image through b layers at $O(Mb^2/w)$ work, two streams into one. One public permutation of $O(M/\sqrt h)$ data words takes them to their recipients. All the long stretches of output, including the operations restoring one cycle, can be calculated there. **O(M) total** word work, including the syntax and verification. The only selectable data wiring can be this one batch. Holding the data wires fixed costs $O(M\sqrt h)$ by a simple implementation.
3. **A conditional price of fixed wiring.** [Assumption](212-destinations.md), [distance argument](213-wire.md), [tradeoff](218-sockets.md). On an infinite sequence of lengths the static cost above is tight assuming a constant bound on coding advantage for undirected multiple unicast (the stated weaker form of the k-pairs conjecture). Allow arbitrary local functions of bounded numbers of words, even chosen by the public steering parameter. Give S gates q freely selectable transmissions at any points of the computation, set by that parameter without knowing the independent messages. Then $S+q\log(2+q)=\Omega(M\sqrt h)$. So one needs $\Omega(M/\sqrt h)$ selectable words at linear work, matching (2). Free addressing by the messages themselves is outside this statement. In the specified tree geometry the corresponding lower bound is **unconditional**. For general primitive binary BWT, without the envelope restriction, the fixed-wire lower bound is conditionally linear in the number of **bits**, while [an adaptive upper bound](../packed-inversion/README.md) is sublinear. An improvement past the stated conditional bound would construct unbounded coding gaps.

## A physical test of a mathematical inference

[Predictions](219-probe.md), [results, controls and limitations](220-confirm.md). A and F both verify structure and use the small image computation. A has one variable block permutation, F a fixed series of switches. R performs the same syntax and structural checks, then reconstructs the last column from those controls and uses a dense ordinary inversion. N is the unmodified 0.5.24 general serial API. All include allocation and check CRCs. Trusted h and b for the specialised readers. 18 independent complete streams in each pass from 4,816,998 compressed bytes to 9,584,640 decoded.

| Median paired CPU ratios, single VM CPU | First A/N | Repeat A/N | First A/F | Repeat A/F |
| --- | ---: | ---: | ---: | ---: |
| Independent bytewise CRC in A,F,R | .632 | .633 | 1.011 | .995 |
| Also match the CPU compilation target | .636 | .622 | .989 | .992 |
| Also share the project CRC implementation | .280 | .281 | .992 | .991 |

The first A/N prediction failed. In the fully matched trials the specialisation changes the total substantially, even paying to recognise the envelope. F achieves essentially the same benefit. At height 12 and six free layers the permutation step takes 512 logical word transfers for A versus 3,072 for F. The information separation is real in its model. Its contribution to this finite speed contrast is hard to see. Same decoder outputs and checks in every case. These examples do **not** say how to acquire an analogous computation on unstructured bit streams, and price neither the i9 nor the registered pin.

## Reproduction

Linux x86-64 with Skylake AVX2 and BMI2 features, GCC C++20, Python 3.11 with NumPy, bzip2, Rust (tested on 1.90.0). Use a fresh private scratch path that does not yet exist. BASE is a separate [baseline checkout](https://github.com/lmmx/mibz2/tree/b292a2add4cf6718ae054369fb510fead4fc6c84). Run in this folder using **absolute paths**.

~~~sh
bash check.sh "$BASE" "$SCRATCH" 2
~~~

Choose an available CPU, or omit the third argument for just the deterministic tests including ASan and UBSan. Several minutes. The new CSVs and summaries appear in scratch. Original aggregate rounds and quantiles here in socket0.txt and socket1.txt (base), target_socket0.txt and target_socket1.txt, matched_socket0.txt and matched_socket1.txt. The first two used the original harness before adding the optional matched CRC entry point. Newly generated timings will differ.

* [Binary test](binary_ports.py), [output](binary_ports.txt). Primitive cyclic sorts on both alphabets.
* [Source](ports.py), [full test](ports_check.py), [output](ports_check.txt). 82 actual bzip2 files through independent cyclic sorting and MTF, libbz2 and both serial and three-thread project APIs. SHA-256 checks of the 18 saved files and another CLI decode test.
* [Independent specialised inverse](sockets.hpp), [driver](socket_read.cpp), [test](socket_check.py), [output](socket_check.txt). Both methods on 214 positive and 849 negative tests. This code recognises a narrow family, with small trusted test parameters, assertions enabled. It is not a parser for arbitrary files.
* [Clock](socket_time.cpp), [Rust comparison](socket_ffi.rs), [paired controls](socket_stats.py). Every delivered byte compared outside timing.

The numbered notes are the original record with workspace file names. These sources are flat here except for [the two reused helpers](../lastbit). No source data supplied to the reader by the encoder beyond the compressed file and h,b.

[A fresh reproduction](rebuilt.txt) passed the deterministic tests. Matched A/N .285 and .292. Matched A/F 1.007 and 1.053. The latter also falls just outside my predicted 5% range. See the end of [the record](220-confirm.md).
