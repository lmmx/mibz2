"""Coverage of the address domain, retaining the spare tag bit for fallback."""

from pathlib import Path

rows = [
    list(map(int, line.split()[1:]))
    for line in (Path(__file__).parent / "data/price.log").read_text().splitlines()
]
summed = [sum(col) for col in zip(*rows)]
print("word lengths 1/2-16/17-32/33-255/256+", summed[3:])
print("<=32", sum(summed[3:6]) / sum(summed[3:]))
for j in (1, 2):
    print(
        4 << j,
        "fit",
        sum(r[j] <= min(65535, 1 << (31 - r[0])) for r in rows),
        len(rows),
        "max bytes",
        max(r[j] for r in rows) * (4 << j),
    )
