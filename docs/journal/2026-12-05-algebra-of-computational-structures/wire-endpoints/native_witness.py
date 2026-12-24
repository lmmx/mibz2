"""On three pairs of actual BWTs, test which observations distinguish the answers.

Source M = 4bc2911318a28685447596a3821b20ef052fb8af. M:src/open.rs
split, Pass::take, wire_fwd_edges and the nonqueued branch fix retention,
packing and order. M:src/open/endpoint.rs Dictionary::code returns the byte
for a literal. Each text uses all 32 different bytes once; RLE1 is identity.
The tiny examples test the native mathematical wire observations. They do
not require or assert production Open admission.
"""

import bz2
from itertools import groupby


def native(text):
    n = len(text)
    assert sorted(text) == list(range(32))
    compressed = bz2.compress(bytes(text))
    assert compressed[:4] == b"BZh9" and compressed[4:10] == bytes.fromhex("314159265359")
    assert bz2.decompress(compressed) == bytes(text)
    flags_and_primary = int.from_bytes(compressed[14:18], "big")
    assert flags_and_primary >> 31 == 0  # present-day nonrandomised block
    stored_primary = (flags_and_primary >> 7) & 0xFFFFFF
    rotations = sorted((text[i:] + text[:i], i) for i in range(n))
    last = bytes(text[(i - 1) % n] for _, i in rotations)
    primary = next(r for r, (_, i) in enumerate(rotations) if i == 0)
    assert primary == stored_primary == 0
    retained = []
    for _, run in groupby(range(n), key=last.__getitem__):
        rows = list(run)
        retained.extend([len(rows) <= 16 or r == primary for r in rows])
    assert all(retained)
    cuts = {(primary + k * n // 16) % n for k in range(16)}
    assert cuts == set(range(0, n, 2))
    fl = sorted(range(n), key=last.__getitem__)  # stable F-to-L permutation
    row = primary
    output = bytearray()
    for _ in range(n):
        row = fl[row]
        output.append(last[row])
    assert row == primary and bytes(output) == bytes(text)
    return last, fl, cuts


def view(text, order, edge):
    last, succ, cuts = native(text)
    n = len(succ)
    bits = max(1, (n - 1).bit_length())
    pred = [succ.index(v) for v in range(n)]
    packed = [(last[v] << bits) | v for v in succ]
    visits = list(range(n))
    if order == "queued":
        visits.sort(key=lambda v: (last[v], v))
    u, v = edge
    pos = visits.index(v)
    assert pred[v] == u
    prefix = set(visits[:pos])
    head, weight = u, 0
    while head not in cuts and head in prefix:
        head = pred[head]
        weight += 1
    path = [v]
    while succ[path[-1]] in prefix:
        path.append(succ[path[-1]])
        if path[-1] in cuts:
            break
    assert len(path) == 3 and path[-1] not in cuts
    previous_v = visits[pos - 1]
    # Both observations include the complete previous and current forward
    # words, the committed first successor word, origins, and both weights.
    observation = (
        pos,
        pred[previous_v],
        packed[pred[previous_v]],
        u,
        v,
        packed[u],
        packed[v],
        head,
        weight,
        len(path) - 1,
    )
    return observation, path, last.hex()


def check_local(order, edge, texts):
    first, second = [view(t, order, edge) for t in texts]
    assert first[0] == second[0] and first[1][-1] != second[1][-1]
    print(order, "local observation", first[0], "right paths", first[1], second[1])
    print(order, "last columns", first[2], second[2])


def roots(text):
    last, succ, cuts = native(text)
    table, words = [], []
    start = 0
    for _ in range(len(cuts)):
        u, spelled = start, bytearray()
        while True:
            v = succ[u]
            spelled.append(last[v])
            u = v
            if u in cuts:
                break
        table.append((start, u, len(spelled)))
        words.append(bytes(spelled))
        start = u
    assert start == 0 and b"".join(words) == bytes(text)
    # The per-source literal code, width and spelling length are fixed.
    literals = [(u, last[v], 1, 1) for u, v in enumerate(succ)]
    return table, words, literals


def main():
    check_local(
        "queued",
        (9, 3),
        [
            [0, 1, 2, 4, 6, 7, 8, 9, 3, 5, a, 10, 12, b, *range(14, 32)]
            for a, b in [(11, 13), (13, 11)]
        ],
    )
    check_local(
        "row",
        (15, 9),
        [
            [0, 1, 2, 4, 6, 8, 10, 12, 14, 15, 9, 3, a, 11, 13, b, *range(16, 32)]
            for a, b in [(5, 7), (7, 5)]
        ],
    )
    a, b = [roots([0, i, j, 2, *range(4, 32)]) for i, j in [(1, 3), (3, 1)]]
    assert a[0] == b[0] and a[2] == b[2]
    assert [sorted(x) for x in a[1]] == [sorted(x) for x in b[1]]
    assert a[1][0] != b[1][0] and a[1][1:] == b[1][1:]
    print("same 16 (source, sink, weight) roots", a[0])
    print("same per-source literals, different first segment", a[1][0].hex(), b[1][0].hex())


if __name__ == "__main__":
    main()
