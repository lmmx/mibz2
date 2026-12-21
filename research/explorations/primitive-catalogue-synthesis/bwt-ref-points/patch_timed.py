#!/usr/bin/env python3
"""Build-time patcher adding CLOCK_MONOTONIC component timers to a temporary copy
of libsais v2.12.3 inside target/. Never modifies or commits third-party source.
"""
from __future__ import annotations

import sys
from pathlib import Path

PREAMBLE = """
#include <time.h>
#include <stdint.h>
static inline uint64_t mibz2_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}
/* 0=touch, 1=histogram, 2=bigram_hist_transpose, 3=bigram_starts,
   4=first_symbols, 5=bipsi_scatter, 6=mark_setup, 7=decode_chains,
   8=link_chains, 9=stitch_copy */
static uint64_t g_mibz2_phases[10] = {0};
void timed_libsais_reset_phases(void) {
    for (int k = 0; k < 10; ++k) g_mibz2_phases[k] = 0;
}
void timed_libsais_get_phases(uint64_t out[10]) {
    for (int k = 0; k < 10; ++k) out[k] = g_mibz2_phases[k];
}
"""

REPLACEMENTS = [
    (
        "        checkpoints_count = libsais_unbwt_compute_histogram_checkpoints(T, n, count1, &P[1], checkpoints_shift);",
        "        uint64_t _t0 = mibz2_ns();\n"
        "        checkpoints_count = libsais_unbwt_compute_histogram_checkpoints(T, n, count1, &P[1], checkpoints_shift);\n"
        "        g_mibz2_phases[1] += mibz2_ns() - _t0;",
    ),
    (
        "    libsais_unbwt_compute_bigram_histogram(T, bucket1, count1, bucket2, index, symbol_start, symbol_end, &P[1], checkpoints_count, checkpoints_shift);",
        "    { uint64_t _t0 = mibz2_ns();\n"
        "    libsais_unbwt_compute_bigram_histogram(T, bucket1, count1, bucket2, index, symbol_start, symbol_end, &P[1], checkpoints_count, checkpoints_shift);\n"
        "    g_mibz2_phases[2] += mibz2_ns() - _t0; }",
    ),
    (
        "        libsais_unbwt_calculate_bigram_starts(bucket2, lastc, symbol_start, symbol_end, 1);\n"
        "        libsais_unbwt_calculate_first_symbols(bucket1, n, (uint8_t *)(void *)fastbits);\n"
        "        libsais_unbwt_calculate_biPSI_marks_symbol_rows(T, P, bucket1, bucket2, index, marks, marks_shift, end, 0, n);",
        "        uint64_t _t0 = mibz2_ns();\n"
        "        libsais_unbwt_calculate_bigram_starts(bucket2, lastc, symbol_start, symbol_end, 1);\n"
        "        uint64_t _t1 = mibz2_ns();\n"
        "        libsais_unbwt_calculate_first_symbols(bucket1, n, (uint8_t *)(void *)fastbits);\n"
        "        uint64_t _t2 = mibz2_ns();\n"
        "        libsais_unbwt_calculate_biPSI_marks_symbol_rows(T, P, bucket1, bucket2, index, marks, marks_shift, end, 0, n);\n"
        "        uint64_t _t3 = mibz2_ns();\n"
        "        g_mibz2_phases[3] += _t1 - _t0;\n"
        "        g_mibz2_phases[4] += _t2 - _t1;\n"
        "        g_mibz2_phases[5] += _t3 - _t2;",
    ),
    (
        "    libsais_unbwt_touch(P, n, init_threads);",
        "    { uint64_t _t0 = mibz2_ns(); libsais_unbwt_touch(P, n, init_threads); g_mibz2_phases[0] += mibz2_ns() - _t0; }",
    ),
    (
        "                    libsais_unbwt_decode_chains_symbol_rows(P, first_symbols, first_shift, symbol_ends, chains, count, chains_batch, &chains_taken, U, slack, U_chunks, links, chunks_count, &chunks_taken);",
        "                    uint64_t _td0 = mibz2_ns();\n"
        "                    libsais_unbwt_decode_chains_symbol_rows(P, first_symbols, first_shift, symbol_ends, chains, count, chains_batch, &chains_taken, U, slack, U_chunks, links, chunks_count, &chunks_taken);\n"
        "                    g_mibz2_phases[7] += mibz2_ns() - _td0;",
    ),
    (
        "        chains[0].row = (sa_uint_t)start; chains[0].next = P[start]; chains[0].length = 0; chains[0].successor = ~(sa_uint_t)0;",
        "        uint64_t _tm0 = mibz2_ns();\n"
        "        chains[0].row = (sa_uint_t)start; chains[0].next = P[start]; chains[0].length = 0; chains[0].successor = ~(sa_uint_t)0;",
    ),
    (
        "    {\n        fast_uint_t c, linked = 0, position = 0;",
        "    g_mibz2_phases[6] += mibz2_ns() - _tm0_outer;\n"
        "    uint64_t _tl0 = mibz2_ns();\n"
        "    {\n        fast_uint_t c, linked = 0, position = 0;",
    ),
    (
        "    fast_uint_t cycle           = 0;",
        "    fast_uint_t cycle           = 0;\n    uint64_t _tm0_outer = mibz2_ns();",
    ),
    (
        "        cycle = position;\n    }\n\n    {\n        uint8_t * RESTRICT A = (uint8_t *)(void *)P;",
        "        cycle = position;\n    }\n    g_mibz2_phases[8] += mibz2_ns() - _tl0;\n    uint64_t _ts0 = mibz2_ns();\n\n    {\n        uint8_t * RESTRICT A = (uint8_t *)(void *)P;",
    ),
    (
        "            if (omp_thread_num < omp_num_threads) { libsais_unbwt_copy(U + omp_block_start, A + omp_block_start, omp_block_size); }",
        "            if (omp_thread_num < omp_num_threads) { libsais_unbwt_copy(U + omp_block_start, A + omp_block_start, omp_block_size); }\n"
        "            g_mibz2_phases[9] += mibz2_ns() - _ts0;",
    ),
]


def main() -> None:
    src = Path(sys.argv[1]).read_text()
    out = Path(sys.argv[2])
    # Remove unused _tm0 line cleanly via simple substitution
    reps = [
        (old, new)
        for old, new in REPLACEMENTS
    ]
    for old, new in reps:
        cnt = src.count(old)
        if cnt != 1:
            raise SystemExit(f"expected 1 match for snippet, got {cnt}:\n{old}")
        src = src.replace(old, new, 1)
    src = src.replace("        uint64_t _tm0 = mibz2_ns();\n", "", 1)
    out.write_text(PREAMBLE + "\n" + src)


if __name__ == "__main__":
    main()
