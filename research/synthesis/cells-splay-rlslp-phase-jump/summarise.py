#!/usr/bin/env python3
"""Summarise data/wikidata.jsonl into aggregate, admitted-only, and refused-only slices."""

import json
import sys
from pathlib import Path


def summarise(label: str, rows: list[dict]) -> None:
    """Print separated operation, stopping, and timing aggregates for a slice of blocks."""

    def total(key: str) -> float:
        return sum(r[key] for r in rows)

    ec = int(total("elem_cuts"))
    ties = int(total("elem_ties"))
    strict = ec - ties
    ph = int(total("cross_phases"))
    fr = int(total("cross_full_rot"))
    sk = int(total("cross_sum_kappa"))
    mk = max((r["cross_max_kappa"] for r in rows), default=0)
    ewr = int(total("elem_init_wread") + total("elem_induce_wread"))
    esw = int(total("elem_init_swr") + total("elem_induce_swr"))
    c_wr_tot = int(
        total("cross_init_wread") + total("cross_search_wread") + total("cross_maint_wread")
    )
    c_sw_tot = int(total("cross_init_swr") + total("cross_induce_swr"))
    ch_wr_tot = int(
        total("chunk_init_wread") + total("chunk_search_wread") + total("chunk_maint_wread")
    )
    ch_sw_tot = int(total("chunk_init_swr") + total("chunk_induce_swr"))
    print(
        f"=== {label} ({len(rows)} blocks, rows={int(total('n')):,}, bands d={int(total('d')):,}) ==="
    )
    print(
        f"  elem_cuts={ec:,} (ties={ties:,} [{100 * ties / ec:.1f}%], strict={strict:,}); "
        f"cross_phases={ph:,} (phases+ties={ph + ties:,}, step_reduction={100 * (1 - (ph + ties) / ec):.1f}%)"
    )
    print(
        f"  mean strict cuts/phase={strict / ph:.3f}; mean elem cuts/(phase+tie)={ec / (ph + ties):.3f}"
    )
    print(
        f"  complete rotations (kappa>=1): {fr} phases ({100 * fr / ph:.5f}% of phases), "
        f"sum_kappa={sk}, max_kappa={mk}"
    )
    print(
        f"  SplayCross stops: TieStop={int(total('cross_tie_stops')):,} "
        f"({100 * total('cross_tie_stops') / ph:.1f}%), "
        f"WinnerChange={int(total('cross_wchange_stops')):,} "
        f"({100 * total('cross_wchange_stops') / ph:.1f}%)"
    )
    print(
        f"  SplayStop: phases={int(total('stop_phases')):,} (+{int(total('stop_phases')) - ph:,}), "
        f"mark_stops={int(total('stop_mark_stops')):,}"
    )
    print(
        f"  non-monotone loser-width phases (k>=3): "
        f"{int(total('non_mono_ge3')):,}/{int(total('phases_ge3')):,} "
        f"({100 * total('non_mono_ge3') / max(1, total('phases_ge3')):.1f}%)"
    )
    print(
        f"  ElemCells:  width_reads={ewr:,} (init={int(total('elem_init_wread')):,}, "
        f"induce={int(total('elem_induce_wread')):,}), "
        f"slot_writes={esw:,} (init={int(total('elem_init_swr')):,}, "
        f"induce={int(total('elem_induce_swr')):,}), "
        f"rules={int(total('elem_rules')):,}, time={total('elem_ms'):.1f} ms"
    )
    print(
        f"  SplayCross: search_wread={int(total('cross_search_wread')):,} "
        f"({total('cross_search_wread') / total('elem_induce_wread'):.2f}x elem induce), "
        f"total_wread={c_wr_tot:,} ({c_wr_tot / ewr:.1f}x), "
        f"total_swr={c_sw_tot:,} ({c_sw_tot / esw:.1f}x), "
        f"rules={int(total('cross_rules')):,} "
        f"({100 * (total('cross_rules') - total('elem_rules')) / total('elem_rules'):+.1f}%), "
        f"time={total('cross_ms'):.1f} ms ({total('cross_ms') / total('elem_ms'):.1f}x elem)"
    )
    print(
        f"  ChunkSplay: search_wread={int(total('chunk_search_wread')):,} "
        f"({total('chunk_search_wread') / total('elem_induce_wread'):.2f}x elem induce), "
        f"total_wread={ch_wr_tot:,} ({ch_wr_tot / ewr:.1f}x), "
        f"total_swr={ch_sw_tot:,} ({ch_sw_tot / esw:.1f}x), "
        f"rules={int(total('chunk_rules')):,} "
        f"({100 * (total('chunk_rules') - total('elem_rules')) / total('elem_rules'):+.1f}%), "
        f"time={total('chunk_ms'):.1f} ms ({total('chunk_ms') / total('elem_ms'):.1f}x elem)"
    )
    print(
        f"  Shipped Cells={total('shipped_cells_ms'):.1f} ms, "
        f"ForcedCells={total('shipped_forced_ms'):.1f} ms"
    )


def main() -> None:
    """Read a per-block JSONL ledger and print aggregate, admitted, and refused breakdowns."""
    path = Path(sys.argv[1])
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    summarise("ALL 233 WIKIDATA BLOCKS", rows)
    summarise("ADMITTED BY SHIPPED CELLS", [r for r in rows if r["admitted"]])
    summarise("REFUSED BY SHIPPED CELLS", [r for r in rows if not r["admitted"]])


if __name__ == "__main__":
    main()
