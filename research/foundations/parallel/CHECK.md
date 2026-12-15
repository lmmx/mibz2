# Finite checks and scope

## §132. Parallel bands, a finite audit

Implemented the general case of §131 on trusted binary trees with unequal leaf depths in bands.hpp. The representation is explicit on nodes, with two lists of the interval records, one in each order. It reads packed decisions. In this version a transmitted field is simply the d-bit local number paired with the d-bit residue. The DFS register pass supplies the addresses. Job prefixes are propagated on the **original**, sometimes radically larger, branching tree, with a count of every node touched. Transfers operate on packed contiguous bit slices between unaligned offsets including those of the fields. This is a serial test of the mathematical dependencies, including disjoint result positions, not an implementation of the parallel run time. It uses up to 30 levels per band, 32-bit indices including bit offsets and 64-bit registers. Stress inputs stay within those limits. As usual all assertions must be enabled.

The generator retains exact arrival lists by explicit stable forks. At **every** scale compare all translated positions and maximality, in both orders, then run a separate two-way payload test with arbitrary 1–64 bit values sent down to individual leaf positions and a different set sent to the root. The root being a leaf is included. Used optimized and address/undefined sanitizer builds. Results in test_bands.txt (identical under sanitizers). 32,351 trees with 31,959 exhaustive cases, 129,404 maps, 26,486,570 scalar checks on routed positions. 239,710 paid job checkpoints cost 1,910,175 original node visits (2,667,562 bound), and 1,133,006 recovered ordinals required a nonzero high part. 4,729,040 arbitrary messages checked in each direction. No failure. The little program deliberately produces **redundant** maps even on tiny examples and makes no speed assertion.

A detail about the record bound. For a forest, per band the number of initial records equals the number of nonempty entrances doing work. This is bounded by the number of active original decision nodes assigned to the band. Further records inject into changes within those nodes' packed split strings. Thus the total over a scale is at most R. This is the bound actually checked. At a band entry whose parents are also present, its incoming and outgoing maps are independent. Temporary state at an exit may be reused as entrance state in the next band after the two orders of the previous records have been stored.


## §137. Executable checks

**Ordered comparison graphs.** mixer.hpp and test_mixer.cpp, with binary code and column helpers in coissue.hpp. 15 artificial binary columns, 293,483,520 positions. Each comes from an independent cyclic ordering of the smaller alphabet spelling. The checker verifies the restored binary column and the smaller column against the template using packed ranks, then walks **every** bit of the claimed primitive lap independently. It also constructs the actual list addresses of each required comparison and checks every protected order, including both ends of each edge and every clone. Two different mutation counts for small and large cases, 316 rejections in total. The two largest use 131,072 lanes each, with a two-stage small graph and a single stage of 65,536 ports (24,576 edges), respectively. The proof uses much larger k,g. The executable checks finite identities without testing the asymptotic spectral constants. The executable uses the same binary order and comparison orientations as the proof.

**Tail.** pass_tail.hpp and test_pass_tail.cpp. Exact match with an explicit FIFO on 44,700 inputs, including every mask of deletion positions (last position always deleted) and every mask of questions through length eight. Also cases reaching 900,000 steps with very different loss rates and occupancies. 177,798 schedules forcing the switch at different cutoffs all the way to zero passes, 39,811,563 queue positions, 1,764,382 deaths in the remaining tails and 11,052,854 questions in those tails. Every deletion number, position, pass and ordered list checked. Includes the single label asked on every one of 900,000 passes. The finite composition uses ordinary sorting for the two interval orders, and the grid implementation uses actual packed histories, not a scan of every label in each pass. Vector containers, scalar loops and serial merges take the place of the parallel memory and span implementation.

**Connected test.** parallel_inverse.hpp and test_parallel_inverse.cpp. Single-column solver, no call to an ordinary BWT inverter or other source of trajectories. Starts with the packed column built from the given bytes and a mask of requested ranks. Finite variants. Enumerate present contexts in 128 bits with a sparse map, k chosen in [1,32] subject to $4kb\le128$. Take eight seeded degree-four candidates on the observed names modulo $2^{61}-1$. This need not meet the theoretical small-population guarantee of the exhaustive search. Every ordering gives exact coverage. Scan literal choice runs, compile unary cells and termination bits by part, suppress absent nodes and unary choices, generate the exact map levels of 1,2,6 and 18 as needed. The final maps can be chained at extremely large heights here. Pass an independent full terminal number and ordinal through each remaining map. Use packed periodic opening, shortening to the smallest phase before each ring, and the tail procedure above. Build both directions of the list ranking by the colour rule. Assign each word of each requested answer to the piece containing its first symbol, going to following pieces only within that word. The packing of characters within a single word here is scalar. Check single writers and full coverage.

Check every returned symbol, marked return, distance and lap length against direct independent stable traversal, including repeated and nonprimitive cycles. 22,376 columns with 6,504,444 positions and 1,314,496 external questions. Every binary column through length six, ternary through length four, all masks and k=1,2,3. Seeded and structured examples include very long periodic stretches, open trajectories going both ways, closed cycles and mixed questions. 199,497 ordinary, 888,248 on trajectories with deaths and 226,751 closed. Maximum actual split depth 65, 222,935 high parts needed, 7,542 tail deaths, 832,082 queried tail positions, max 20 list contraction stages and 1,316,671 output words. The 1,415,031 pieces were visited 5,629,054 times on the two contraction descents. All four executable checks above and in §132 matched in optimized and address/undefined sanitizer builds. Measurements in the four test_*.txt files (one copy each). These checks exercise the algorithms' data dependencies. They do not measure a parallel implementation, physical work constants, or any i9 rate.

**Pinned one-copy check.** The same connected program with k=4, residual threshold zero and the primary as its only mark on each block. Begin from the trusted entropy observer, check the complete traversal and pack the RLE1 result. Exact byte comparison with bzip2 -dc, SHA-256 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf. All 431 blocks, 209,706,557 positions, 15,148,086 L runs, 209,700,196 output bytes. 54 periodic positions (33 on silent cycles). Just 4,658,042 initial records on the simplified binary split lists and 10,225,221 word transfers for the endpoints routed through nontrivial trees. These two numbers would be terribly misleading on their own. **256,502,926** nonempty contexts across lengths 1 to 16. **102,923,677** auxiliary ordinary starts. **478,046,217** item appearances across both contraction descents with a maximum of 24 stages each way. Compare also §92's previous greedy experiment, 93,846,175 transitions just on large blocks under a different priority selection. Here there are even more transitions. A vast opening of tiny instances made the central decision problem simple. The low cost for it describes the wrong complexity if the act of making the instances is not paid. This intentionally aggressive extrapolation of k is an identity and count audit, **not** a decoder speed claim. There is almost no periodic work on the pin. That part needs the synthetic tests. No block CRC work in this program, no i9 timing.

## Reproduction

Linux, GCC supporting C++20, 64-bit. Assertions enabled throughout. These programs expect nonmalformed mathematical data within the documented finite bounds. The .txt files are expected output. The runs without arguments are self-contained and do not use the pin.

~~~sh
set -eu
d=$(mktemp -d)
for t in test_bands test_mixer test_pass_tail test_parallel_inverse
do
  g++ -std=c++20 -O3 -Wall "$t.cpp" -o "$d/$t"
  "$d/$t" >"$d/$t.txt"
  cmp "$d/$t.txt" "$t.txt"
done
~~~

I also used -march=skylake here on compatible machines, and separate builds with -O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all. Tests take longer with these checks. The proof checker uses packed binary masks with a portable fallback when BMI2 instructions are unavailable. The integrated program with argument 431 accepts the trusted **pre-MTF entropy records**, one pinned copy, little endian, and writes raw bytes. Allow several minutes on one CPU. To create the records, BASE is an absolute checkout of b292a2add4cf6718ae054369fb510fead4fc6c84, and WIKI the compressed copy SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915. I used Rust 1.90.0. Continue in the same shell here.

~~~sh
mkdir "$d/src"
cp ../connection-halving/entropy.rs "$d/src/main.rs"
cat >"$d/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = {path = "$BASE"}
EOF
cargo build --release --manifest-path "$d/Cargo.toml" --target-dir "$d/target"
"$d/target/release/observation" "$WIKI" >"$d/entropy"
"$d/test_parallel_inverse" 431 <"$d/entropy" >"$d/decoded" 2>"$d/counts"
cmp "$d/counts" parallel_pin.txt
bzip2 -dc "$WIKI" >"$d/reference"
cmp "$d/decoded" "$d/reference"
sha256sum "$d/decoded"
~~~
