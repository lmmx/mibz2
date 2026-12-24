"""Finite, direct oracles for k-local emission. Run with Python 3, standard library only."""

from itertools import groupby, product


def cyclic_order(text):
    rotations = [text[i:] + text[:i] for i in range(len(text))]
    return sorted(range(len(text)), key=rotations.__getitem__)


def local_lengths(text, order, k, *, strict=True, outputs=None):
    """Exact permitted earlier match lengths at each position, clipped at the primary."""
    n = len(text)
    lengths = [set() for _ in text]
    for x, i in enumerate(order):
        for j in order[max(0, x - k) : x + k + 1]:
            if j >= i:
                continue
            end = min(n - i, i - j) if strict else n - i
            for size in range(1, end + 1):
                if text[i + size - 1] != text[j + size - 1]:
                    break
                if outputs is not None:
                    left = b"".join(outputs[i : i + size])
                    right = b"".join(outputs[j : j + size])
                    if left != right:
                        continue
                lengths[i].add(size)
    return lengths


def greedy(lengths, threshold):
    steps = []
    i = 0
    while i < len(lengths):
        size = max(lengths[i], default=0)
        if size >= threshold:
            steps.append((i, size))
            i += size
        else:
            i += 1
    return steps


def optimum(lengths, threshold):
    """Maximise covered bytes, then minimise the number of copies."""
    best = [(0, 0)] * (len(lengths) + 1)
    for p in range(len(lengths) - 1, -1, -1):
        best[p] = best[p + 1]
        for size in lengths[p]:
            if size >= threshold:
                coverage, negative_count = best[p + size]
                best[p] = max(best[p], (coverage + size, negative_count - 1))
    coverage, negative_count = best[0]
    return coverage, -negative_count


def rank_obstruction():
    k, threshold, m, d, b = 4, 16, 160, 32, 16
    u = bytes(range(64, 64 + m))
    bridge = bytes(range(32, 32 + b))
    e, a, cs, h = bytes([0]), bytes([1]), range(2, 2 + k), bytes([2 + k])
    text = u + a + bridge + u[:d] + e + bridge + u + h
    target = len(u) + len(a) + len(bridge) + d + len(e)
    text += b"".join(u[1:] + bytes([c]) for c in cs)
    # Distinct ordinary symbols preclude RLE1 count packets.
    assert all(len(list(g)) < 4 for _, g in groupby(text))
    for label, sa in (
        ("linear", sorted(range(len(text)), key=lambda i: text[i:])),
        ("cyclic", cyclic_order(text)),
    ):
        lengths = local_lengths(text, sa, k)
        events = greedy(lengths, threshold)
        copied = sum(size for _, size in events)
        optimum_bytes, optimum_copies = optimum(lengths, threshold)
        assert (target, b + d) in events
        assert all(not lengths[i] for i in range(target + b + 1, target + b + m))
        assert optimum_bytes - copied == m - d
        assert optimum_bytes - copied > (threshold - 1) * optimum_copies
        print(
            f"{label} k={k} L={threshold}: greedy {copied}, optimum {optimum_bytes}, "
            f"loss {optimum_bytes - copied}, minimum optimum copies {optimum_copies}"
        )


def rle_outputs(text):
    last = None
    run = 0
    output = []
    for value in text:
        if run == 4:
            output.append(bytes([last]) * value)
            last = None
            run = 0
        else:
            run = run + 1 if value == last else 1
            last = value
            output.append(bytes([value]))
    assert run != 4
    return output


def rle_witness():
    text = bytes(map(int, "1112222112"))
    outputs = rle_outputs(text)
    raw = b"".join(outputs)
    canonical = bytearray()
    for value, group in groupby(raw):
        width = len(list(group))
        canonical += bytes([value]) * min(width, 4)
        if width >= 4:
            canonical.append(width - 4)
    assert canonical == text
    order = cyclic_order(text)
    encoded = local_lengths(text, order, 1)
    decoded = local_lengths(text, order, 1, outputs=outputs)
    assert (greedy(encoded, 2)[0], greedy(decoded, 2)[0]) == ((7, 3), (8, 2))
    column = bytes(text[i - 1] for i in order)
    rank = order.index(8)
    assert column[rank - 1 : rank + 2] == bytes([1, 1, 1])
    print("RLE1: first encoded copy at 7; first decoded-safe copy at 8, interior rank", rank)


def mixed_depth_witness():
    text = b"aabab"
    sa = cyclic_order(text)
    source = [None] * len(text)
    depth = [0] * len(text)
    for x, i in enumerate(sa):
        p = (i - 1) % len(text)
        if x and text[p] == text[sa[x - 1] - 1]:
            source[p] = (sa[x - 1] - 1) % len(text)
            depth[p] = depth[source[p]] + 1
    assert source == [None, 3, 4, 0, None] and depth == [0, 2, 1, 1, 0]
    out = [None] * len(text)
    out[0], out[4] = text[0], text[4]
    out[3] = out[0]
    out[1:3] = out[3:5]
    assert bytes(out) == text
    print("Fixed-source mixed-depth witness: two memcpy calls, three earliest-level pieces")


def cyclic_profiles():
    seam_example = bytes((0, 1, 0, 1, 1, 1))
    sa = cyclic_order(seam_example)
    column = bytes(seam_example[i - 1] for i in sa)
    assert sa.index(0) == 0 and sa.index(2) == 1
    assert column[0] == column[1] == column[2]
    assert greedy(local_lengths(seam_example, sa, 1), 2)[0] == (2, 2)
    tests = transitions = regret_cases = 0
    for n in range(2, 10):
        for letters in product(range(2), repeat=n):
            text = bytes(letters)
            if (text + text).find(text, 1) < n:
                continue
            sa = cyclic_order(text)
            primary = sa.index(0)
            column = [text[i - 1] for i in sa]
            global_matches = {
                strict: local_lengths(text, sa, n, strict=strict) for strict in (False, True)
            }
            for k in (1, 2, 3):
                lengths = local_lengths(text, sa, k, strict=False)
                lpf = [max(values, default=0) for values in lengths]
                for x, p in enumerate(sa):
                    if x < k or x + k >= n or abs(x - primary) <= k:
                        continue
                    if len(set(column[x - k : x + k + 1])) == 1:
                        assert lpf[p] == max(0, lpf[p - 1] - 1)
                        transitions += 1
                tests += 1
                for strict, unrestricted in global_matches.items():
                    local = local_lengths(text, sa, k) if strict else lengths
                    for threshold in (2, 3):
                        global_bytes, copies = optimum(unrestricted, threshold)
                        local_bytes = sum(w for _, w in greedy(local, threshold))
                        missing = sum(
                            threshold in a and threshold not in b
                            for a, b in zip(unrestricted, local)
                        )
                        assert global_bytes - local_bytes <= (threshold - 1) * copies + missing
                        regret_cases += 1
    print(f"{tests} primitive cyclic profiles, {transitions} off-boundary steps checked")
    print(f"{regret_cases} additive bounds versus the unrestricted optimum checked")


if __name__ == "__main__":
    rank_obstruction()
    rle_witness()
    mixed_depth_witness()
    cyclic_profiles()
