"""Check actual pre-RLE1 routes, bit cursor, bytes and admission."""

from itertools import product
from pathlib import Path
import re
import subprocess
import sys

from cases import block, crc, first_stream, grammar_cases, lib, psi, rust, stream, walk
from model import bwt, retained, unrle


def trace(probe, L, o, selectors=None):
    """Read a genuine block at bit 32, then call the two run methods directly."""
    raw = walk(L, o)
    plain = unrle(raw)
    body = block(L, o, plain or b"", selectors=selectors)
    data = stream(body)
    if len(L) > 100000:
        assert len(L) <= 200000
        data = b"BZh2" + data[4:]
    row = inspect(probe, L, o, data, 32 + len(body[0]))
    return data, plain, row


def inspect(probe, L, o, data, expected_end):
    """Check framing and the entire bytes returned on both sides of inversion."""
    raw = walk(L, o)
    observed = subprocess.run([probe], input=data, capture_output=True, check=True, timeout=20)
    end, count, gate, normal, forced = observed.stderr.decode().split()
    assert raw and observed.stdout == L + raw
    assert int(end) == expected_end
    assert forced == "true"
    return [len(L), o, end, count, gate, normal, forced, f"{crc(raw):08x}"]


def overfull():
    """Use RUNB and EOB on a selected table with Kraft sum 5/4."""
    body, check = block(b"AA", 0, b"AA")
    # The RUNA code 4 cannot fit two bits. RUNB and EOB both fit.
    table = "00010" + "0" + "110" + "0"
    second = "00010" + "000"
    sample = stream((body[:156] + table + second + "01", check))
    text = Path(__file__).with_name("CodeCheck.lean").read_text()
    literal = text.split("def sample : List UInt8 := [")[1].split("]")[0]
    assert len(sample) == 36 and sample == bytes(map(int, re.findall(r"\d+", literal)))
    return sample


def long_cases():
    """Retained ranks separated by a vacant epoch and a run crossing a cut."""
    pair = b"B" * 16 + b"C" * 16
    yield "straddle", (pair * 2048)[:-1] + b"AA", b"A", [65535, 65536], 737
    pair = b"A" * 16 + b"C" * 16
    yield "skip", b"B" + pair * 4096 + b"BC", b"B", [0, 131073], 117064


def check(probe, api):
    """Observe bit parsing, column production and inverse paths on identical input."""
    print("case\tn\torigin\tend-bit\tsymbols\ttakes-runs\tnormal-open\tforced-open\twalk-crc")
    for name, L, o in [
        ("nonimage", b"AB", 0),
        ("miss", b"AB", 1),
        ("periodic", b"AA", 1),
        ("raw-flip", b"BA", 0),
        ("partial-cycle", b"ABA", 1),
        ("lifo", b"ABA", 0),
        ("four-eof", b"AAAA", 0),
        ("capped-7", b"A" * 7, 0),
        ("outright-11", b"A" * 11, 0),
        ("thin-16", b"A" * 16, 8),
        ("mark-17", b"A" * 17, 8),
        ("equal-gaps", b"B" * 17 + b"A", 0),
        ("reverse-35", b"B" * 17 + b"A" * 18, 0),
        ("cap-128", b"A" * 128, 0),
        ("extra-selectors", b"A", 0),
        ("EOB-50", b"BA" * 24 + b"B", 0),
        ("EOB-51", b"BA" * 25, 0),
    ]:
        data, plain, row = trace(probe, L, o, 18003 if name == "extra-selectors" else None)
        if name.startswith("EOB"):
            assert int(row[3]) == int(name[4:])
        if plain is not None:
            assert lib(data) == plain == rust(api, "serial", data)
        print(name, *row, sep="\t")
    # Smallest n with a skipped row and at least 256 survivors at limit 16.
    L = b"B" * 16 + b"A" + b"".join(bytes([c]) * 16 for c in range(67, 81)) + b"Q" * 14 + b"0" * 17
    raw = walk(L, 271)
    assert len(L) == 272 and retained(L, 271) == [*range(255), 271]
    rotations = sorted(raw[j:] + raw[:j] for j in range(len(raw)))
    assert bwt(raw) == L and len(set(rotations)) == 272 and rotations.index(raw) == 271
    data, plain, row = trace(probe, L, 271)
    assert row[5] == "true" and first_stream(data) == lib(data) == plain == raw
    assert rust(api, "serial", data) == rust(api, "parallel", data) == raw
    print("lanes-272", *row, sep="\t")
    grammar = dict(grammar_cases())
    for name, L, end in [
        ("delta-loop", b"A", 212),
        ("literal-256", b"\xff", 972),
        ("switch-51", b"BA" * 25, 311),
    ]:
        print(name, *inspect(probe, L, 0, grammar[name], end), sep="\t")
    # Selector rank 1 moves table 1 to front. Rank 0 then selects it again.
    L = b"BA" * 25
    plain = unrle(walk(L, 0))
    body, check_crc = block(L, 0, plain)
    assert body[155:] == "00" + ("00010" + "0000") * 2 + "10" * 50 + "11"
    alt = body[:155] + "100" + "00010" + "0000" + "00011" + "0000" + "010" * 50 + "011"
    for name, col, data, end, expected in [
        ("overfull-36", b"AA", overfull(), 208, b"AA"),
        ("selector-mtf", L, stream((alt, check_crc)), 361, plain),
        ("runb", b"AAB", stream(block(b"AAB", 0, b"AAA")), 212, b"AAA"),
        ("zero", b"\0", stream(block(b"\0", 0, b"\0")), 208, b"\0"),
    ]:
        assert lib(data) == first_stream(data) == expected
        assert rust(api, "serial", data) == rust(api, "parallel", data) == expected
        print(name, *inspect(probe, col, 0, data, end), sep="\t")
    assert crc(b"\0") == 0xB1F7404B
    for name, L, byte, ranks, period in long_cases():
        o = ranks[0]
        S = retained(L, o)
        assert len(S) == len(L)
        assert [j for j, i in enumerate(S) if L[i] == byte[0]] == ranks
        step = psi(L)
        seen = set()
        x = o
        while x not in seen:
            seen.add(x)
            x = step[x]
        assert x == o and len(seen) == period and ranks[1] in seen
        data, plain, row = trace(probe, L, o)
        assert row[5] == "true" and plain is not None
        assert lib(data) == plain
        assert subprocess.check_output(["bzip2", "-dc"], input=data, timeout=20) == plain
        for mode in ("serial", "parallel", "open"):
            assert rust(api, mode, data) == plain
        print(name, *row, sep="\t")
    checked = normal = forced = 0
    for n in range(1, 7):
        for t in product(b"AB", repeat=n):
            for o in range(n):
                _, _, row = trace(probe, bytes(t), o)
                checked += 1
                normal += row[5] == "true"
                forced += row[6] == "true"
    assert checked == forced == 642
    print(f"binary n=1..6: checked={checked}, normal={normal}, forced={forced}", file=sys.stderr)


if __name__ == "__main__":
    check(*sys.argv[1:])
