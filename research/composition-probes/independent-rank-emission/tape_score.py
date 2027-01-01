"""Price the advance E6 screen, using CPU-ms and GB/s in decimal units."""
import csv
from pathlib import Path
from collections import Counter

P = Path(__file__).resolve().parent
reference = {
    "wiki": (233, 2286440, 1647746, 169337, 32908218),
    "h06": (136, 1773737, 1773737 - 679730, 71533, 15569369),
}
passed = True
for cell, expected in reference.items():
    counts = Counter()
    with (P/"evidence"/f"E6-{cell}.txt").open() as data:
        for row in csv.DictReader(data, delimiter=" "):
            counts.update({k:int(v) for k,v in row.items()})
    actual = tuple(counts[k] for k in ["blocks","steps","joins","cold","logical"])
    assert actual == expected, (cell, actual, expected)
    print(cell, *[f"{k}={v}" for k,v in counts.items()])
    cold = counts["cold_gift"]/counts["cold"]
    hot = counts["hot_gift"]/(counts["joins"]-counts["cold"])
    print(f"coverage hot={hot:.4%} cold={cold:.4%}")
    gifts = counts["hot_gift"]+counts["cold_gift"]
    assert gifts == counts["left"]+counts["right"]
    factor = 4 if cell == "wiki" else 1
    for rate in [25, 75]:
        traffic = counts["moved_saved"]/(rate*1e6)
        net = (traffic + (gifts-1.25*counts["joins"])/5.05e6)*factor
        print(f"copies={factor} GB/s={rate} CPU_ms_net={net:.4f} sensitivity_wall_ms={net*.079:.4f} to {net*.10:.4f}")
        if rate == 25:
            passed &= (net >= 13.2 and cold>=.5) if cell=="wiki" else net>0
print("gate", passed)
