"""Executable independent state model for ordered handoff.

Abstract all plan bodies by an arbitrary completion order. Taking a packet
assigns its range irrevocably. Epoch joins preserve outstanding slots.
"""

from collections import deque
from itertools import product


def verify(slots, window, lengths):
    """Explore every completion order and either exact or maximal growth."""
    n = len(lengths)
    start = (0, 0, (None,) * slots, 0, 0)
    queue = deque([start])
    seen = set()
    while queue:
        state = queue.popleft()
        if state in seen:
            continue
        seen.add(state)
        front, issued, ring, consumed, capacity = state
        if not (0 <= issued - front <= window and sum(lengths[:front]) == consumed <= capacity):
            raise ValueError("prefix")
        for i, t in enumerate(ring):
            if t is not None and not (front <= t < issued and i == t % slots):
                raise ValueError("orphan")
        if front == n:
            if any(t is not None for t in ring):
                raise ValueError("retained")
            continue
        if issued < n and issued - front < window:
            queue.append((front, issued + 1, ring, consumed, capacity))
        for t in range(front, issued):
            i = t % slots
            if ring[i] == t:
                continue
            if ring[i] is not None:
                raise ValueError("collision")
            queue.append((front, issued, ring[:i] + (t,) + ring[i + 1 :], consumed, capacity))
        i = front % slots
        if ring[i] is None:
            continue
        if ring[i] != front:
            raise ValueError("wrong ticket")
        end = consumed + lengths[front]
        if end > capacity:
            for new in {end, sum(lengths)}:
                queue.append((front, issued, ring, consumed, new))
        else:
            queue.append((front + 1, issued, ring[:i] + (None,) + ring[i + 1 :], end, capacity))
    return len(seen)


def check():
    """Check miniature schedules and injectivity at the actual window bound."""
    count = 0
    for slots in range(1, 6):
        for w in range(1, slots + 1):
            for sizes in product((1, 192, 193), repeat=4):
                count += verify(slots, w, sizes * 3)
    print(count, "reachable states across miniature geometries")
    try:
        verify(3, 4, (1,) * 9)
    except ValueError as exc:
        print("one slot too few detected", exc)
    else:
        raise ValueError("negative control not detected")
    # The actual bound for all worker counts, including the final short
    # window. Consecutive unassigned tickets must map injectively.
    for workers in range(1, 11):
        for origin in range(40):
            if len({i % 40 for i in range(origin, origin + 4 * workers)}) != 4 * workers:
                raise ValueError("actual window collision")
    print("all 400 window/origin pairs injective")


if __name__ == "__main__":
    check()
