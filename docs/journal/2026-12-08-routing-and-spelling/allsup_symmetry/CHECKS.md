# Allsup's pairing idea on the six admitted BWT columns

**The visit reductions reproduce. The current C++ implementations cost more instructions than Open.** Across 5,399,692 encoded bytes, the depth-three bounded reader makes 80,251 outer visits. These use 160,501 residual records and 4,378,666 grammar child lookups. Construction alone costs 1,584M Callgrind instructions against 49.4M for pinned Rust Open. [Comparison and measurement definitions](COST.md) · [Proofs with thesis references](proofs.md) · [Expected SHA-256 values, lengths and counts](expected.csv).

## What is preserved

10 December 2026, continuing the [separate exchange](../../2026-12-08-exchange/nonstandard-pa-groups-leads.md). [64c70b76](https://github.com/lmmx/mibz2/commit/64c70b76a41a2543dd76f53e1a776124fdedf20d) already placed both bundles here during this independent rerun. All 15 vendored files match the uploaded recreation, including the nine files of the separately supplied follow-up. Both supplied scripts work unmodified.

* [pair-transport-recreated](pair_transport/README.md) contains the **recreated** dense C++17 commuting-repair reader. Its output on the six real inputs is now in [the rerun CSV](reproduction/pair_transport_rerun.csv). The historical archive and its original interval code were lost. This is a fresh test of the recreation.
* [paired-returns](pair_transport/followup/README.md) contains the surviving C++17 interval constructor, bounded and compact readers, linear checker, proofs and original CSVs. The separately supplied notes match its README byte for byte.
* ZIP SHA-256 for the recreation is `12764de147a449337c74f4f0a4bdb277aee598278fe7e18f489742cb2bdfea88`. For paired returns it is `e9f923c7dbfffa8bf757960f1f2730299a3c7a1b9dd3e7d9312024a2d2026d06`. Every extracted file was compared with the upload and checked against the included manifests.
* The data and thesis are external. [Manifest](manifest.json) is copied exactly from [data/admitted-bwt at 41c03a5](https://github.com/lmmx/mibz2/tree/41c03a5b22d630adb171231f5225da348b8055af/admitted-bwt). The six L columns used here were extracted independently from the 12 pinned Wikidata windows. All six SHA-256 values and Git blob IDs match that commit. Block IDs are zero-based among blocks of at least 65,536 rows.
* The original thesis PDF in the supplied recovery archive matches the [University of Birmingham PDF](https://etheses.bham.ac.uk/id/eprint/20/1/Allsup07PhD.pdf), SHA-256 `07405118a96b69a4d2f1058d5ea9876f78ae35b4ce2b0922324254ea515e4939`. The finite constructions do not depend on the recovered typesetting.

## Reproduce from a checkout

Use Python 3, a C++17 compiler named g++, and the admitted branch. The example uses a temporary directory and leaves the checkout untouched. If the data are already available set `columns` to the directory containing the six L files and manifest.

```sh
set -eu
d=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry
work="$(mktemp -d)"
git fetch origin refs/heads/data/admitted-bwt
git archive 41c03a5b22d630adb171231f5225da348b8055af admitted-bwt | tar -x -C "$work"
columns="$work/admitted-bwt"
python3 -B "$d/verify.py" "$columns" "$work/results"
```

[verify.py](verify.py) verifies the bundle hashes, checks all six columns and compiles both readers and the field verifier with `g++ -O3 -std=c++17`. It compares the supplied follow-up's three output CSVs byte for byte. It also checks [orbits.csv](orbits.csv), [singleton.csv](singleton.csv) and [expected.csv](expected.csv). See [the cost protocol](COST.md) for the separate commands that collect profiles.

The rerun passed 73,736 marked binary column/depth cases for the dense reader, 40,782 marked inputs at four depths for both follow-up readers, and 24,224 ordered matching pairs for the field verifier. These are three different test populations.

## Expected results

Each table cell below gives **dense Hamming visits / bounded visits / compact side transitions**. The compact reader takes two steps per routed pair on these single-cycle inputs. At a singleton primary it absorbs that record and rotates the output. The full 64-digit input and output hashes are in [expected.csv](expected.csv) and [input.csv](input.csv).

| Block | Primary | Open | Depth 1 | Depth 2 | Depth 3 | Depth 7 | Marked output |
|---:|---:|---:|---|---|---|---|---|
| 0 | 264045 | 89,874 | 44,382 / 27,738 / 55,476 | 30,906 / 19,001 / 38,002 | 19,462 / 8,774 / 17,548 | 14,477 / 5,791 / 11,582 | Exact |
| 2 | 320807 | 112,070 | 46,596 / 26,443 / 52,886 | 33,129 / 18,016 / 36,032 | 27,107 / 13,404 / 26,808 | 17,513 / 7,100 / 14,200 | Exact |
| 85 | 325088 | 156,404 | 56,829 / 30,973 / 61,946 | 35,997 / 18,619 / 37,236 | 27,382 / 11,877 / 23,752 | 20,549 / 7,281 / 14,560 | Exact |
| 143 | 802868 | 196,841 | 79,921 / 39,296 / 78,592 | 56,659 / 25,646 / 51,292 | 44,460 / 17,132 / 34,264 | 29,299 / 9,656 / 19,312 | Exact |
| 207 | 205180 | 135,921 | 67,360 / 35,569 / 71,138 | 44,344 / 22,133 / 44,266 | 33,400 / 14,287 / 28,574 | 23,639 / 8,787 / 17,574 | Exact |
| 210 | 791429 | 204,281 | 77,656 / 37,050 / 74,100 | 50,777 / 22,996 / 45,992 | 38,696 / 14,777 / 29,554 | 28,209 / 9,434 / 18,868 | Exact |
| **Total** | — | 895,391 | 372,744 / 197,069 / 394,138 | 251,812 / 126,411 / 252,820 | 190,507 / 80,251 / 160,500 | 133,686 / 48,049 / 96,096 | Exact |

All 24 block/depth cases spell every byte and have full period n. The original tests compare the output to the stable-sort permutation and check the primary period. [reference.py](reference.py) instead computes LF directly and fills the output backwards. The price runs compare the isolated readers and Rust Open against those exact bytes before RLE1. No downstream stream CRC, malformed-stream behaviour, throughput or hardware timing is claimed.

## What the algebra predicts

[The derivation](proofs.md) distinguishes three statements.

1. Proposition 5.3.8 uses the involution to make the exceptional support invariant by adjoining its image. In finite rows the cost is at most a factor two. This does not make the exceptions invariant under the forward permutation.
2. Proposition 6.2.2 motivates the rank metric by the codimension of the fixed space. For linear maps commuting with the adjacent matching, the minimum rank of P − G is (b − c)/2 outside characteristic two and (b − c + e)/2 in characteristic two. The matching proof and witnesses are finite additions. The odd optimum may require a linear map outside the permutation group.
3. Section 6.4 motivates the form preserved by the residual matching. Its distance m − c is a finite theorem on the paired residual, with a **different** component count. Renumbering each contracted cycle by ascending even then descending odd IDs proves |δ| ≤ 2 including the wrap. The bound depends on that layout. The 23-bit route excludes spelling and addressing.

[orbits.py](orbits.py) and [orbit.inc](orbit.inc) check the identities directly. They build dense matchings from the independently sorted presentation in fields.cpp, count every disrupted input pair, and check the primary and the first returns of the Hamming witness. They are outside the measured implementations.

| Block | Interrupted pairs, depth 3 | Additional pair | Singleton mark | Bounded visits | Residual parts |
|---:|---:|---:|---:|---:|---:|
| 0 | 8,773 | 1 | 0 | 8,774 | 17,548 |
| 2 | 13,403 | 1 | 0 | 13,404 | 26,808 |
| 85 | 11,876 | 0 | 1 | 11,877 | 23,753 |
| 143 | 17,131 | 1 | 0 | 17,132 | 34,264 |
| 207 | 14,286 | 1 | 0 | 14,287 | 28,574 |
| 210 | 14,776 | 1 | 0 | 14,777 | 29,554 |
| **Total** | **80,245** | **5** | **1** | **80,251** | **160,501** |

The interrupted-pair identity holds **within each block before any extra cut**. At depth three the original graph gives b = 234,992, c = 74,502, e = 71,508. The two optimal ranks are 80,245 and 115,999. The Hamming correction changes 190,501 coordinates. The compact residual has 80,250 pairs and 3,289 components, so the symplectic rank distance is 76,961. None of these ranks is a lower bound on decoder instructions.

## The missing singleton count

[singleton.cpp](singleton.cpp) independently reconstructs the *accounting* of the lost interval experiment. It enumerates the two possible singleton fringes of each source site on the terminal overlap, skips the primary departure and retains the singleton-to-singleton arrows with the source byte attached. It runs the surviving `Partial::eliminate` on that ordered subsequence. A separate pointwise oracle checks every entrance, interior label, exit and covered coordinate. The path length includes its exit byte. This check is for the admitted single-cycle inputs.

It recovers **576,242** interval steps on 704,890 singleton rows at depth three. Of the 74,503 paths, 63,023 have at most 15 bytes and 74,433 at most 63. That leaves exactly 70 longer paths. This agreement recovers the historical counts without identifying the lost implementation. The later constructor consumes 378,033 singleton jump probes instead, with jump preparation and path scheduling charged separately in [phases.csv](phases.csv).
