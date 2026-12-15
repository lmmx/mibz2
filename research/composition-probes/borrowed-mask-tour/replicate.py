"""Fresh-Vec replication for the held streams and same-kernel controls."""

from interaction import interaction, pages
from score import score

for h in ("", "H"):
    for prefix in ("d", "o"):
        controls = [prefix + s + h for s in ("2c2", "3c2")]
        if prefix == "d":
            controls.extend(["o3c1" + h, "o3c2" + h])
        score("replicate", prefix + "3c1" + h, *controls)
p = pages("replicate", ["d2c2", "d3c1", "d3c2", "o2c2", "o3c1", "o3c2"])
for a in ("d", "o"):
    interaction(p, a + "3c1H", a + "2c2H", a + "3c1", a + "2c2")
