"""Recheck the block populations, each access identity, the frozen split and verdicts."""

import csv
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent


def read(path, text_columns):
    with path.open() as stream:
        return [
            {k: v if k in text_columns else int(v) for k, v in row.items()}
            for row in csv.DictReader(stream, delimiter="\t")
        ]


ends = read(HERE / "endpoints.tsv", {"block", "order"})
chunks = read(HERE / "chunks.tsv", {"block", "order", "crc32_bzip2"})
base = read(HERE.parent / "row-wiring/cost/by-block.tsv", {"block"})
ids = [r["block"] for r in base]
assert len(ids) == len(set(ids)) == 233
keys = {(b, order) for b in ids for order in ("queued", "row")}
assert {(r["block"], r["order"]) for r in ends} == keys and len(ends) == len(keys)
assert {(r["block"], r["order"]) for r in chunks} == keys and len(chunks) == len(keys)
blocks = {r["block"]: r for r in base}
for r in ends:
    m = r["m"]
    l = r["only_left"] + r["both"]
    right = r["only_right"] + r["both"]
    assert m == blocks[r["block"]]["m"]
    assert m == r["birth"] + l + r["only_right"]
    assert r["birth"] - r["both"] == 16 and 0 < r["right_ge2"] <= right
    assert r["F_u_read_B"] == 4 * (l if r["order"] == "row" else m)
    assert r["W_v_read_B"] == 4 * right and r["W_h_read_B"] == 4 * l
    assert r["T_v_read_B"] == 4 * (m - 16) and r["F_t_write_B"] <= 4 * m
    assert r["peak_unfinished_paths"] <= r["peak_paths"]
    assert r["added_logical_B"] == sum(
        r[k]
        for k in (
            "F_init_B",
            "T_init_B",
            "F_u_read_B",
            "T_v_read_B",
            "W_h_read_B",
            "W_v_read_B",
            "T_h_write_B",
            "W_h_write_B",
            "F_t_write_B",
            "lens_read_B",
            "long_fields_read_B",
            "roots_read_B",
        )
    )
    assert r["T_h_write_B"] == r["W_h_write_B"] == r["F_u_shared_B"] == 4 * m


def emit(order, pop, metric, unit, value):
    print(order, pop, metric, unit, value, sep="\t")


print("order\tsplit\tmetric\tunit\tvalue")
for order in ("queued", "row"):
    for pop, subset in (("first117", ids[:117]), ("last116", ids[117:]), ("all", ids)):
        selected = set(subset)
        e = [r for r in ends if r["order"] == order and r["block"] in selected]
        c = [r for r in chunks if r["order"] == order and r["block"] in selected]
        for field in (
            "m",
            "birth",
            "only_left",
            "only_right",
            "both",
            "right_ge2",
            "left_ge2",
            "split_u",
            "split_v",
            "u_plus1",
            "u_back",
            "v_plus1",
            "v_back",
            "h_plus1",
            "h_back",
            "t_plus1",
            "t_back",
        ):
            emit(order, pop, field, "events_x1", sum(r[field] for r in e))
        for field in (
            "F_init_B",
            "T_init_B",
            "F_u_read_B",
            "T_v_read_B",
            "W_h_read_B",
            "W_v_read_B",
            "T_h_write_B",
            "W_h_write_B",
            "F_t_write_B",
            "F_u_shared_B",
            "lens_read_B",
            "long_fields_read_B",
            "roots_read_B",
            "added_logical_B",
            "line_base_B",
            "line_candidate_B",
            "small_base_B",
            "small_candidate_B",
        ):
            emit(order, pop, field, "B_x4", 4 * sum(r[field] for r in e))
        for field in ("groups", "code_moves", "peak_live_chunks", "supplied_sparse_resident_B"):
            emit(order, pop, field, "sum_distinct_blocks", sum(r[field] for r in c))
        for field in ("acquisition_logical_B", "delivery_logical_B"):
            emit(order, pop, field, "B_x4", 4 * sum(r[field] for r in c))
        for rows, field, denom in ((e, "peak_paths", "m"), (c, "peak_live_chunks", "tokens")):
            values = [r[field] / r[denom] for r in rows]
            emit(order, pop, field + "_under_m_over_32", "blocks", sum(x <= 1 / 32 for x in values))
            for label, fn in (("min", min), ("median", median), ("max", max)):
                emit(order, pop, field + "_" + label, "per_block", fn(r[field] for r in rows))
                emit(
                    order, pop, field + "_fraction_" + label, "fraction", format(fn(values), ".8f")
                )
        for field in ("right_ge2", "added_array_capacity_B", "F_T_W_capacity_B"):
            for label, fn in (("min", min), ("max", max)):
                emit(order, pop, field + "_" + label, "per_block", fn(r[field] for r in e))
        emit(
            order, pop, "peak_C32_capacity_B", "per_worker_B", max(r["total_capacity_B"] for r in c)
        )
        emit(
            order,
            pop,
            "added_eight_worker_bound_B",
            "eight_reused_arenas_B",
            8 * max(r["added_array_capacity_B"] for r in e),
        )
tagged = read(HERE / "boundary.tsv", {"block", "order", "crc32_bzip2"})
cache = read(HERE / "chunk-lines.tsv", {"block", "order"})
for result in (tagged, cache):
    assert len(result) == len(keys) and {(r["block"], r["order"]) for r in result} == keys
for a, b, lines in zip(chunks, tagged, cache, strict=True):
    assert (a["block"], a["order"]) == (b["block"], b["order"]) == (lines["block"], lines["order"])
    assert a["groups"] == b["groups"] and a["code_moves"] == b["moves"]
    assert a["crc32_bzip2"] == b["crc32_bzip2"]
    assert a["acquisition_logical_B"] - b["acquisition_logical_B"] == 20 * b["m"] + 64
    assert a["delivery_logical_B"] - b["delivery_logical_B"] == 64
    assert a["supplied_sparse_resident_B"] - b["supplied_sparse_B"] == 64
    assert b["acquisition_logical_B"] > a["acquisition_logical_B"] / 2
    assert lines["added_cold_resident_B"] == 128 * sum(
        lines[k] for k in ("cid_lines", "page_pointer_lines", "arena_lines")
    )
for order in ("queued", "row"):
    for pop, subset in (("first117", ids[:117]), ("last116", ids[117:]), ("all", ids)):
        rows = [r for r in tagged if r["order"] == order and r["block"] in subset]
        model = [r for r in cache if r["order"] == order and r["block"] in subset]
        for field in (
            "acquisition_logical_B",
            "delivery_logical_B",
            "cid_init_B",
            "cid_near_read_B",
            "cid_head_repair_write_B",
            "cid_tail_repair_write_B",
            "cid_head_near_write_B",
            "cid_tail_near_write_B",
            "first_code_write_B",
            "code_move_read_B",
            "code_move_write_B",
        ):
            emit(order, pop, "tagged_" + field, "B_x4", 4 * sum(r[field] for r in rows))
        emit(
            order,
            pop,
            "tagged_supplied_sparse_B",
            "B_distinct",
            sum(r["supplied_sparse_B"] for r in rows),
        )
        emit(
            order,
            pop,
            "tagged_peak_excluding_F",
            "B_per_worker",
            max(r["producer_capacity_excl_F_B"] for r in rows),
        )
        emit(
            order,
            pop,
            "tagged_peak_including_F",
            "B_per_worker",
            max(r["producer_capacity_excl_F_B"] + r["shared_F_capacity_B"] for r in rows),
        )
        emit(
            order,
            pop,
            "tagged_cold_fresh",
            "B_x4",
            4 * sum(r["added_cold_resident_B"] for r in model),
        )
        emit(
            order,
            pop,
            "tagged_first24_arena",
            "B_x4",
            4 * 128 * sum(r["arena_first24_lines"] for r in model),
        )
