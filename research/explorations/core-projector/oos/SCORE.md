# Out-of-sample score (read after the freeze at 9b10511)

Measured paired medians against A, default build, 15 rounds on wikidata, from the sweep
branches as pushed (`origin/research/hot-loop-chain-huffman` e5bbe1df4c,
`results/screen-default.txt`; `origin/research/hot-loop-chain-mtf-front` 905591fa35,
`results/time-default-wikidata.txt`). Both were measured on the same kind of host: a 4-vCPU
Emerald Rapids VM (Raptor Cove cores). Under the frozen rule, then, the scored model is
`emeraldrapids` for both kernels.

| kernel | arm | predicted (emeraldrapids) | class | predicted (skylake) | class | measured |
|---|---|--:|--:|--:|--:|--:|
| Huffman | V1 | 1.206 | 3 | 0.955 | 1 | 0.986 |
| | V5 | 1.399 | 4 | 0.961 | 1 | 0.992 |
| | V2 | 1.125 | 3 | 1.136 | 3 | 0.997 |
| | V3 | 0.921 | 1 | 1.027 | 2 | 0.998 |
| | A | 1 | 2 | 1 | 1 | 1 |
| | V4 | 1.368 | 4 | 0.947 | 1 | 1.004 |
| | V6 | 1.017 | 2 | 1.002 | 1 | 1.006 |
| MTF front | V0 (≡V2) | 0.999 | 2 | 0.992 | 1 | 0.990 |
| | A (≡A2) | 1 | 2 | 1 | 1 | 1 |
| | V3b | 0.895 | 1 | 0.949 | 1 | 1.002 |
| | V3 | 0.891 | 1 | 0.965 | 1 | 1.007 |
| | V13 (≡V123) | 0.899 | 1 | 1.058 | 2 | 1.039 |
| | V1 (≡V12) | 1.000 | 2 | 1.051 | 2 | 1.081 |
| | V4 | 1.172 | 3 | 1.242 | 3 | 1.102 |
| | V1234 | 1.073 | 2 | 1.212 | 3 | 1.163 |

## Verdict under the frozen rule

- **Huffman, emeraldrapids (scored): miss.** The measured best arm (V1) sits in predicted class 3.
  The model predicted a 52% spread; the measured spread is 2%, and every arm ties at 8.5%.
- **MTF front, emeraldrapids (scored): miss.** The measured best arm (V0) is in predicted class 2.
  The model put V3, V3b and V13 about 11% ahead; they measured +0.2% to +3.9%.

Neither scored prediction passed. The out-of-sample result is two misses.

## Unscored observation (the skylake model, also frozen)

- MTF front: the measured best arm is in class 1. No pair the model put in different classes is
  measured in the opposite order. Spearman is +0.76 over 8 arms. The three predicted classes
  ({V0, A, V3b, V3} < {V13, V1} < {V4, V1234}) are the measured grouping. The model's spread
  (31%) is larger than the measured spread (17.5%).
- Huffman: this passes the rule's letter only because no measured difference is large enough
  to invert. The model wrongly separated V2 (+14%) and V3 (+3%, class 2). Spearman is +0.07.

That skylake did better than the host-matched model is an observation, not a prediction.
LLVM's Golden Cove scheduling model, with dispatch 6, gives memory-free AVX2 arithmetic
credit that the Raptor Cove host does not deliver here. Every Huffman arm is bound by
mispredicts at run ends and by its dependency chain. On that loop, both models'
throughput terms add differences the hardware hides; the sweep's own journal names the same
mov-elimination error in llvm-mca's Skylake model.

`score.py` and `score-raw.txt` hold the exact computation (Spearman, inverted pairs and mean
absolute ratio error per model).
