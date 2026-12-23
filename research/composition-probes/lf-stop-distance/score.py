import math
import statistics as st
import sys
from pathlib import Path

for path in map(Path, sys.argv[1:]):
    samples = {}
    for idx, line in enumerate(path.read_text().splitlines()):
        i, s, c, w = line.split()[:4]
        k = (int(i), s)
        assert int(i) == idx // 2 and k not in samples
        samples[k] = (int(c) / 1e6, int(w) / 1e6)
    n = len(samples) // 2 - 1
    for j, name in enumerate(("CPU", "wall")):

        def col(arm, samples=samples, j=j, n=n):
            return [samples[i, arm][j] for i in range(1, n + 1)]

        b, a = col("stock"), col("test")
        l = [math.log(x / y) for x, y in zip(a, b)]
        mu = st.mean(l)
        z = {7: 2.447, 9: 2.306, 11: 2.228, 15: 2.145, 21: 2.086, 25: 2.064, 31: 2.042}[
            n
        ]
        d = z * st.stdev(l) / math.sqrt(n)
        print(
            path.stem,
            name,
            n,
            *[
                round(x, 4)
                for x in (
                    st.median(b),
                    st.median(a),
                    math.exp(mu),
                    math.exp(mu - d),
                    math.exp(mu + d),
                )
            ],
            sum(x < 0 for x in l),
        )
