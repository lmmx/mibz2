"""Check two order-isomorphic RLE1 blocks and their relative offset gauges.

Uses bzip2's length observation: four consecutive literals make the next
encoded byte a count. The pending state therefore needs no previous byte.
No third-party packages are required.
"""

from itertools import product


EMPTY = (-1, 0)
PENDING = (-1, 4)
ASSIGNMENTS = ((2, 3, 4, 5, 6, 7), (2, 3, 4, 6, 7, 8))


def step(state, byte):
    previous, streak = state
    if state == PENDING:
        return EMPTY, byte
    streak = streak + 1 if previous == byte else 1
    return (PENDING if streak == 4 else (byte, streak)), 1


def run(word, state):
    states = [state]
    weights = []
    for byte in word:
        state, emitted = step(state, byte)
        states.append(state)
        weights.append(emitted)
    return states, weights


def macro(assignment, variant):
    a, b, c, d, e, f = assignment
    letters = (c, d, e, f) if variant else (a, b, e, f)
    return tuple(byte for byte in letters for _ in range(4))


def differences(word, entering_pair):
    first, left = run(word, entering_pair[0])
    second, right = run(word, entering_pair[1])
    return list(zip(first, second)), [x - y for x, y in zip(left, right)]


def cyclic_lf(text):
    rows = sorted(range(len(text)), key=lambda p: text[p:] + text[:p])
    inverse = {position: i for i, position in enumerate(rows)}
    return [inverse[(p - 1) % len(text)] for p in rows], inverse


def check_macro_gauges():
    for index, values in enumerate(ASSIGNMENTS):
        pair = (values[-1], 3), PENDING
        # Work in sixteenths to keep the affine potential integral.
        potential = {pair: 0}
        totals = []
        for choice in (0, 1):
            states, increments = differences(macro(values, choice), pair)
            assert states[0] == states[-1] == pair
            totals.append(sum(increments))
            if index == 0:
                height = 0
                for target, increment in zip(states[1:], increments):
                    height += 16 * increment - 2
                    assert potential.setdefault(target, height) == height
                assert height == 0
        assert totals == ([2, 2] if index == 0 else [2, 3])


def check_chain(choices, values, index):
    f = values[-1]
    shared = sum((macro(values, choice) for choice in choices), ())
    text = (f,) * 3 + shared + (20,) + (10,) * 4 + shared + (21,)
    left, right = 3, 3 + len(shared) + 5
    states, weights = run(text, EMPTY)
    pair = (f, 3), PENDING
    assert (states[left], states[right]) == pair
    sums = [0]
    for a, b in zip(weights[left : left + len(shared)], weights[right:]):
        sums.append(sums[-1] + a - b)

    lf, rows = cyclic_lf(text)
    for j in range(len(shared) + 1):
        assert rows[right + j] == rows[left + j] + 1
        if j % 16 == 0:
            t = j // 16
            assert (states[left + j], states[right + j]) == pair
            assert sums[j] == 2 * t + index * sum(choices[:t])
    return lf


def main():
    check_macro_gauges()
    paths = rows = 0
    for size in range(1, 9):
        for choices in product(range(2), repeat=size):
            first = check_chain(choices, ASSIGNMENTS[0], 0)
            second = check_chain(choices, ASSIGNMENTS[1], 1)
            assert first == second
            paths += 1
            rows += 2 * (16 * size + 1)
    print(f"{paths} paired LF instances; {rows} adjacent suffix pairs verified.")
    print("Macro drifts per 16 bytes are (2, 2) and (2, 3).")
    print("A single finite-state affine gauge fits every edge in the first instance.")


if __name__ == "__main__":
    main()
