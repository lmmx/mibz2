"""Check ChatGPT's 21:59Z examples with the k-local machinery: the four-copy orientation counterexample, the
same-BWT pair, and (ab)^m a."""

import os, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
exec(
    open(os.path.join(HERE, "greedy_vs_optimal.py")).read().split("\nif __name__ == '__main__':")[0]
)
U = bytes(range(1, 129))
s1, s2, s3, s4 = 252, 250, 253, 251  # s2 < s4 < s1 < s3, all > U
T = U + bytes([s1]) + U + bytes([s2]) + U + bytes([s3]) + U + bytes([s4])
n = len(T)
sa = sa_doubling(T, False)
lcp = lcp_array(T, sa)
order = [int(sa[x]) // 129 + 1 for x in range(n) if sa[x] % 129 == 0]
print("suffix order of the four copies of U:", order)
for k in (1, 2, 3):
    lim = lim_k(sa, lcp, k, True)
    print(
        f"  k={k}: threshold-greedy ordinary coverage at L=64: {round(greedy(lim, 64) * n)} bytes, optimal {round(optimal(lim, 64) * n)}"
    )


def cyc_bwt(s):
    rot = sorted(s[i:] + s[:i] for i in range(len(s)))
    return "".join(r[-1] for r in rot)


for w in ("bbaaabaaa", "abbaaabaa"):
    t = w.encode()
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    print(
        w,
        "cyclic BWT",
        cyc_bwt(w),
        "optimal ordinary coverage L=4:",
        round(optimal(lim_k(sa, lcp, len(t), True), 4) * len(t)),
    )
for m in (8, 64):
    w = "ab" * m + "a"
    print(
        f"(ab)^{m}a cyclic BWT runs:",
        len([1 for i, c in enumerate(cyc_bwt(w)) if i == 0 or c != cyc_bwt(w)[i - 1]]),
    )
