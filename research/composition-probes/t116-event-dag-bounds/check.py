#!/usr/bin/env python3
"""Conditional classified-trace certificates, not a cache/timing predictor."""

import itertools
import json
from collections import Counter


class Cache:
    """Cold four-way LRU demand classifier with one shared ledger."""

    def __init__(self):
        self.sets = [[] for _ in range(1024)]
        self.seen = set()
        self.ledger = Counter()

    def touch(self, line, region, reason):
        """Classify and charge one line demand."""
        resident = self.sets[line % 1024]
        result = "hit" if line in resident else ("refill" if line in self.seen else "compulsory")
        self.seen.add(line)
        if line in resident:
            resident.remove(line)
        elif len(resident) == 4:
            resident.pop(0)
        resident.append(line)
        self.ledger[region, reason, result] += 1
        return 1 if result == "hit" else 10, result


class DAG:
    """Finite weighted precedence graph in topological insertion order."""

    def __init__(self):
        self.nodes = []

    def add(self, weight, parents, label):
        """Append one event after its declared predecessors."""
        parents = tuple(parents)
        assert weight >= 0 and all(0 <= p < len(self.nodes) for p in parents)
        self.nodes.append((weight, parents, label))
        return len(self.nodes) - 1

    def certificate(self):
        """Cross-check the recurrence against explicit path enumeration."""
        finish = []
        for weight, parents, _ in self.nodes:
            finish.append(weight + max((finish[p] for p in parents), default=0))

        # Independent backwards enumeration: every root-to-sink path.
        def paths(i):
            weight, parents, _ = self.nodes[i]
            if not parents:
                return [weight]
            return [weight + length for p in parents for length in paths(p)]

        critical = max(finish, default=0)
        assert critical == max((max(paths(i)) for i in range(len(self.nodes))), default=0)
        work = sum(w for w, _, _ in self.nodes)
        assert critical <= work
        return {"work": work, "critical_path": critical, "overlap_credit": work - critical}


def witness(opposed, offset):
    """Return the fully charged abstract two-lane witness."""
    cache, graph = Cache(), DAG()
    tail = []
    trace = []
    # Disjoint physical lines, fixed layout first; offset rotates dictionary only.
    hot, cold = [0, 1], [2, 3]
    length, payload = 1024 * 8 + 4 + offset, 1024 * 9 + 5 + offset
    slabs = [1024 * 16 + 6, 1024 * 17 + 7]

    def access(line, region, reason, parents):
        weight, result = cache.touch(line, region, reason)
        trace.append([line, region, reason, result])
        return graph.add(weight, parents, f"{region}:{reason}:{result}")

    # All setup is serialized and fully charged. No warm cache is supplied free.
    for line in hot:
        tail = [access(line, "edge", "tag_set", tail)]
        tail = [access(line, "edge", "startup", tail)]
    for line, region in [(length, "dict_len"), (payload, "dict_word")]:
        tail = [access(line, region, "setup", tail)]
    for line in slabs:
        tail = [access(line, "slab", "initialize", tail)]
    setup_end = tail[0]
    lane_misses = [[], []]
    lane_weights = [0, 0]
    for round_id in range(2):
        ends = []
        # Canonical classification order: batch, lane, edge/length/word/slab.
        # Runtime overlap does NOT reclassify this tape; see README limitation.
        for lane in range(2):
            is_cold = (round_id == 0) if (not opposed or lane == 0) else round_id == 1
            ptr = cold[lane] if is_cold else hot[lane]
            cur = [access(ptr, "edge", "visit", tail)]
            lane_weights[lane] += graph.nodes[cur[0]][0]
            lane_misses[lane].append(trace[-1][-1] != "hit")
            for line, region in [
                (length, "dict_len"),
                (payload, "dict_word"),
                (slabs[lane], "slab"),
            ]:
                cur = [access(line, region, "visit", cur)]
                lane_weights[lane] += graph.nodes[cur[0]][0]
            ends += cur
        tail = ends
    for line in hot:
        tail = [access(line, "edge", "retry", tail)]
        tail = [access(line, "edge", "tag_restore", tail)]
    certificate = graph.certificate()
    certificate["ledger"] = {":".join(k): v for k, v in sorted(cache.ledger.items())}
    certificate["max_visit_miss_streak_by_lane"] = [
        max(len(list(g)) if hit else 0 for hit, g in itertools.groupby(lane))
        for lane in lane_misses
    ]
    certificate["lane_visit_weights"] = lane_weights
    assert lane_weights == [17, 17]
    certificate["setup_node"] = setup_end
    certificate["trace"] = trace
    return certificate


def finite_checks():
    """Exhaust tiny latency matrices and check dictionary conflicts."""
    count = 0
    # Independent path enumeration for every binary visit-latency matrix here.
    for lanes in range(1, 5):
        for rounds in range(1, 4):
            for bits in itertools.product((0, 1), repeat=lanes * rounds):
                matrix = [
                    [4 + 9 * bits[r * lanes + lane] for lane in range(lanes)] for r in range(rounds)
                ]
                batch = sum(max(row) for row in matrix)
                paths = (
                    sum(matrix[r][choice[r]] for r in range(rounds))
                    for choice in itertools.product(range(lanes), repeat=rounds)
                )
                assert batch == max(paths)
                work = sum(map(sum, matrix))
                independent = max(sum(row[lane] for row in matrix) for lane in range(lanes))
                assert independent <= batch <= work
                # Integer P-resource necessary lower bound (not a predictor).
                assert max(independent, (work + lanes - 1) // lanes) <= batch
                count += 1
    # Compulsory vs refill checks, with competing dictionary traffic.
    cache = Cache()
    seq = [
        (0, "edge"),
        (1024, "edge"),
        (2048, "edge"),
        (3072, "edge"),
        (4096, "dict_word"),
        (0, "edge"),
    ]
    outcome = [cache.touch(line, kind, "visit")[1] for line, kind in seq]
    assert outcome == ["compulsory"] * 5 + ["refill"]
    # Layout sensitivity removes exactly this refill; preserve all demands.
    cache = Cache()
    shifted = [
        cache.touch(line + (341 if kind == "dict_word" else 0), kind, "visit")[1]
        for line, kind in seq
    ]
    assert shifted == ["compulsory"] * 5 + ["hit"]
    return count


def main():
    """Emit deterministic certificates after all checks pass."""
    results = {}
    for offset in (0, 341, 683):
        together = witness(False, offset)
        apart = witness(True, offset)
        assert together["ledger"] == apart["ledger"]
        assert (
            together["max_visit_miss_streak_by_lane"]
            == apart["max_visit_miss_streak_by_lane"]
            == [1, 1]
        )
        assert together["work"] == apart["work"]
        assert apart["critical_path"] - together["critical_path"] == 9
        results[str(offset)] = {"aligned": together, "opposed": apart}
    print(
        json.dumps(
            {
                "finite_latency_matrices_checked": finite_checks(),
                "model_hit_cost": 1,
                "model_miss_cost": 10,
                "witnesses": results,
                "Open_Wikidata_latency_verdict": "UNSEPARATED",
            },
            indent=2,
            sort_keys=True,
        )
    )


if __name__ == "__main__":
    main()
