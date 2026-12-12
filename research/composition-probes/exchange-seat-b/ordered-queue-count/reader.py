"""Count rows from public bands and iterators over sorted occurrence positions."""

from bisect import bisect_right
from heapq import merge


class AscendingPaths:
    def __init__(self):
        self.started = 0
        self.live = []
        self.complete = []

    def observe(self, source, dest, high):
        # Valid upward starts form a prefix of the strictly upward region.
        # At most four cyclic candidates can meet the cut away from their start.
        if source < dest and self.started < 5:
            self.live.append([source])
            self.started += 1
        pending = []
        for path in self.live:
            if path[-1] == source:
                path.append(dest)
                if len(path) == 5:
                    self.complete.append(path)
                    continue
                if dest >= high:
                    continue
            pending.append(path)
        self.live = pending


class Cells:
    def __init__(self, width):
        self.width = width
        self.starts = []
        self.output_bins = []

    def observe(self, source, dest):
        if (not self.starts or source // self.width != self.starts[-1] // self.width
                or dest // self.width != self.output_bins[-1]):
            self.starts.append(source)
            self.output_bins.append(dest // self.width)

    def band(self, source, low, high):
        cell = bisect_right(self.starts, source) - 1
        start = self.output_bins[cell] * self.width
        return range(max(low, start), min(high, start + self.width))


def read_paths(histogram, queues, target, binary=False):
    """All promised candidate paths; binary mode also handles the lower byte.

    The caller can pass fresh generators. Each iterator is advanced only forward.
    The five-path cap also permits one surviving count and four cut-crossing paths.
    """
    n = sum(histogram)
    low = sum(histogram[:target])
    high = low + histogram[target]
    width = 1
    while width ** 3 < n:
        width += 1
    cells = Cells(width)
    upward = AscendingPaths()
    thresholds = [low]
    down_starts = []
    for x, y in enumerate(queues[target], low):
        cells.observe(x, y)
        upward.observe(x, y, high)
        while len(thresholds) < 4 and y >= thresholds[-1]:
            thresholds.append(x)
        if len(thresholds) == 4 and y < x and len(down_starts) < 5:
            down_starts.append((x, y))

    wanted = set()
    for _, y in down_starts:
        wanted.add(y)
        for u in cells.band(y, low, high):
            wanted.add(u)
            wanted.update(cells.band(u, low, high))
    # The missing physical rows enumerate the target queue for the second time
    # logically, using each *other* input iterator once.
    others = merge(*(queue for a, queue in enumerate(queues) if a != target))
    destinations = {}
    lower_byte = AscendingPaths()
    other_count = 0
    other_position = next(others, n)
    x = low
    for position in range(n):
        if position == other_position:
            if binary:
                assert target == 1 and len(histogram) == 2
                lower_byte.observe(other_count, position, low)
            other_count += 1
            other_position = next(others, n)
        else:
            if x in wanted:
                destinations[x] = position
            x += 1
    assert x == high and other_position == n
    paths = upward.complete + lower_byte.complete
    for x, y in down_starts:
        path = [x, y]
        for _ in range(3):
            path.append(destinations[path[-1]])
        paths.append(path)
    return paths, (len(cells.starts), len(wanted))


def surviving_counts(paths, primary):
    return [path[4] for path in paths if primary not in path[1:]]
