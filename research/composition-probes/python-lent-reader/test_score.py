"""Regression checks for the cooperative pilot's exact boundaries and decisions."""

import json
from pathlib import Path

import pytest

import score


def panel():
    """Construct a compact synthetic pair with no decoder timing data."""
    name = "corpora/wikidata.bz2"
    files = {name: "0" * 64}
    row = dict(
        file=name,
        threads=10,
        round=0,
        read_s=0.01,
        wall=0.9,
        cpu=1.1,
        rss_kb=225,
        termination="success",
        err="",
        hash="a8830caee5c511a6",
    )
    cpus = list(range(20))
    env = dict(cores=10, cpus=20, cpus_allowed=cpus, cpu_quota=dict(state="unlimited"))
    batch = dict(
        machine=dict(machine="x86_64", affinity=cpus, files=files, env=env),
        samples=[
            dict(row, arm="py-blocks@child", last_byte_s=0.61),
            dict(row, arm="py-file@child", last_byte_s=0.81),
            dict(row, arm="py-exact@child", api_s=0.6, verify_s=0.1),
            dict(row, arm="py-decompress@child", api_s=0.8, verify_s=0.05),
        ],
    )
    return dict(measure=dict(files=files)), [batch]


def test_protocol():
    """Check the live recipe, both boundaries and the exact round pairing."""
    if score.PLAN.exists():
        plan = json.loads(Path(score.PLAN).read_text())
        score.cooperative.validate(plan)
        assert not score.cooperative.measure_module().validate_measure(plan)
    group = score.cells(*panel())["wikidata", 10][0]
    rounds = {i: group for i in range(12)}
    for arm, base in (("py-blocks", "py-file"), ("py-exact", "py-decompress")):
        result = score.compare(rounds, arm, base, 209_700_196)
        assert result["span"] == pytest.approx((0.75, 0.75, 0.75))
        assert result["wall"] == pytest.approx((1.0, 1.0, 1.0))
        assert result["ms"] == pytest.approx([800, 600])


@pytest.mark.parametrize(
    "index,key,value",
    [
        (0, "hash", "bad"),
        (0, "termination", "exit 1"),
        (1, "rss_kb", 0),
        (1, "read_s", 0.85),
        (1, "last_byte_s", 1),
        (2, "api_s", -0.2),
        (3, "verify_s", 0.2),
    ],
)
def test_invalid(index, key, value):
    """Refuse incorrect output and impossible timings even if a grid was complete."""
    plan, batches = panel()
    batches[0]["samples"][index][key] = value
    with pytest.raises(ValueError):
        score.cells(plan, batches)


def test_decision():
    """The registered knee decides and any real wall harm takes precedence."""
    benefit = (0.8, 0.7, 0.9)
    neutral = (1, 0.99, 1.01)
    loss = (1.1, 1.05, 1.15)
    primary = dict(name="wikidata", threads=10, span=benefit, wall=neutral)
    guard = dict(name="text", threads=4, span=neutral, wall=neutral)
    assert score.decision([primary, guard])["route"] == "advance"
    assert score.decision([dict(primary, span=neutral), guard])["route"] == "inconclusive"
    assert score.decision([primary, dict(guard, wall=loss)])["route"] == "repair"
