"""The six labels and their physical inputs, common to staging and scoring."""

from __future__ import annotations

import json
from pathlib import Path

from assemble import FLAGS, HERE, NAMES, REPO
from check import X4
from lab import WIKI
from parity import decode, require, signature

RECIPE = "bench-settled-word-quanta-i9"
PLAN = REPO / "bench/cooperative" / (RECIPE + ".json")
WRAPPER = (HERE / "child.sh").relative_to(REPO).as_posix()
CONTROLLER = (HERE / "controller.py").relative_to(REPO).as_posix()
X4_OUTPUT = "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
FROZEN = HERE / "frozen.json"
LABELS = {role + "-" + layout: (role, layout) for layout in FLAGS for role in NAMES}
ARMS = [name + "@" + WRAPPER for name in LABELS]
X4_NAME = "research/composition-probes/prefix-budget-placement/wikidata-x4.concat"
X1_NAME = "corpora/wikidata.bz2"
FILES = {
    X4_NAME: "c98e9a391e4d590012fb9846afa1eb9b7430210fbdb15802674413fdb72d1a31",
    X1_NAME: WIKI,
    "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2": "7525a06520fb1751073221249067a61d39731ff3200b31445a137cfbb4942de5",
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2": "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",
    "research/pooled-division/corpora/random.bz2": "69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198",
}
INPUTS = {Path(k).stem: v for k, v in FILES.items()}
INPUTS["wikidata-x4"] = X4
OUTPUTS = {
    "wikidata-x4": (838_800_784, "0bb184f44d120804"),
    "wikidata": (209_700_196, "a8830caee5c511a6"),
    "text-x8": (63_501_400, "826eacf18008d332"),
    "text": (7_937_675, "fc777964fd9417b8"),
    "random": (2_000_000, "bb2c86aa2b3fdab2"),
}


def check_role(label, record, frozen=None):
    if frozen is None:
        frozen = json.loads(FROZEN.read_bytes())
    role, layout = LABELS[label]
    require((record["arm"], record["layout"]) == (role, layout), "mislabelled arm")
    expected = frozen["arms"][label]
    require(
        set(record) == set(expected["config"]) | {"asm", "digest", "executable"},
        "unexpected receipt",
    )
    for k, v in expected["config"].items():
        require(record[k] == v, f"{label} changed {k}")
    facts = decode(record)
    require(signature(facts) == expected["cycles"], f"{label} changed machine paths")
    return facts
