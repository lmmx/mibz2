"""Test the fixed-field and lane-width word-length layouts on pinned prior ledgers."""

import csv
from pathlib import Path

HERE = Path(__file__).resolve().parent
JOURNAL = HERE.parent
REPO = JOURNAL.parents[2]


def table(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def round_trip(m, rank_bits, code_bits, code, height, *, end_bias):
    mask = (1 << rank_bits) - 1
    for end, dst in ((1, 0), (m, m - 1)):
        # The adaptive layout subtracts one so a power-of-two m still fits.
        word = (end - end_bias) | (dst << rank_bits) | (code << (2 * rank_bits))
        word |= height << (2 * rank_bits + code_bits)
        assert word.bit_length() <= 64
        assert (
            (word & mask) + end_bias,
            (word >> rank_bits) & mask,
            (word >> (2 * rank_bits)) & ((1 << code_bits) - 1),
            word >> (2 * rank_bits + code_bits),
        ) == (end, dst, code, height)


def main():
    words = table(JOURNAL / "return-word-routing/open-word-counts.tsv")
    cost = table(JOURNAL / "row-wiring/cost/by-block.tsv")
    # The Rust census includes its test-run preamble and totals. Only the leading
    # decimal block numbers denote records; its first block is numbered one.
    path = REPO / "research/explorations/knuth-dictionary-canonicity/data/wikidata-dict-census.tsv"
    mint = {}
    for line in path.read_text().splitlines():
        cells = line.split("\t")
        if cells[0].isdigit():
            block = int(cells[0]) - 1
            assert block not in mint
            mint[block] = (int(cells[1]), int(cells[3]), int(cells[11]))
    assert len(words) == len(cost) == len(mint) == 233
    print(
        "block",
        "m",
        "bands",
        "max_native_code",
        "max_len",
        "rank_bits",
        "lane_code_bits",
        "height_bits",
        "fixed_fits",
        "lane_fits",
        sep="\t",
    )
    for a, c in zip(words, cost, strict=True):
        assert a["block"] == c["block"] and a["m"] == c["m"]
        n, codes, bands = mint.pop(int(a["block"]))
        assert (n, bands) == (int(a["n"]), int(c["bands"]))
        m, length = int(a["m"]), int(a["max_word"])
        code = 255 + codes
        height = length - 1
        b = max(1, (m - 1).bit_length())
        code_bits = 31 - b
        fixed_fits = code < (1 << 12) and height < (1 << 12)
        lane_fits = code < (1 << code_bits) and height < (1 << (33 - b))
        if fixed_fits:
            round_trip(m, 20, 12, code, height, end_bias=0)
        if lane_fits:
            round_trip(m, b, code_bits, code, height, end_bias=1)
        print(
            a["block"],
            m,
            bands,
            code,
            length,
            b,
            code_bits,
            33 - b,
            int(fixed_fits),
            int(lane_fits),
            sep="\t",
        )
    assert not mint


if __name__ == "__main__":
    main()
