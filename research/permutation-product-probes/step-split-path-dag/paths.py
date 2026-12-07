"""Step-counted path certificates over the existing sparse labelled reference."""

import bisect
import importlib.util
import sys
from dataclasses import dataclass
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[2] / "labelled-interval-contracts/first_return.py"
SPEC = importlib.util.spec_from_file_location("step_split_first_return", SOURCE)
reference = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = reference
SPEC.loader.exec_module(reference)
Band, Domain = reference.Band, reference.Domain


@dataclass(frozen=True)
class Node:
    steps: int
    delta: int
    word: int
    byte_count: int
    height: int
    children: tuple | None


@dataclass
class SplitCounts:
    descended: int = 0
    concat_calls: int = 0
    new_paths: int = 0
    new_words: int = 0
    peak_stack: int = 0


class Paths:
    """Arena-relative paths; child IDs always precede their parents.

    The public constructors maintain the DAG invariants. As in the imported
    reference, arbitrary external mutation of nodes/indices is not supported.
    A path's geometry is a sequence of translations, not a membership proof.
    """

    def __init__(self):
        self.words = reference.Words()
        self.nodes = [Node(0, 0, 0, 0, 0, None)]
        self.ids = {}

    def node(self, path):
        if type(path) is not int or not 0 <= path < len(self.nodes):
            raise ValueError("invalid path id")
        return self.nodes[path]

    def leaf(self, delta, label):
        if type(delta) is not int or not isinstance(label, bytes):
            raise ValueError("leaf needs an integer displacement and bytes")
        word = self.words.intern(label)
        key = ("leaf", delta, word)
        if key not in self.ids:
            self.ids[key] = len(self.nodes)
            self.nodes.append(Node(1, delta, word, len(label), 1, None))
        return self.ids[key]

    def concat(self, left, right):
        a, b = self.node(left), self.node(right)
        if not a.steps:
            return right
        if not b.steps:
            return left
        key = ("concat", left, right)
        if key not in self.ids:
            self.ids[key] = len(self.nodes)
            self.nodes.append(Node(
                a.steps + b.steps, a.delta + b.delta,
                self.words.concat(a.word, b.word), a.byte_count + b.byte_count,
                1 + max(a.height, b.height), (left, right),
            ))
        return self.ids[key]

    def expand(self, path):
        """Explicit output materialisation, never used by split."""
        return self.words.expand(self.node(path).word)

    def split(self, path, steps):
        """Split at an original-step boundary in O(height) arena operations.

        Exactly one child is descended at each level. Rebuilding the two
        boundary spines shares all untouched subpaths and literal payloads.
        No original step, byte or permutation row is enumerated.
        """
        root = self.node(path)
        if type(steps) is not int or not 0 <= steps <= root.steps:
            raise ValueError("split outside path")
        before_paths, before_words = len(self.nodes), len(self.words.nodes)
        counts, stack = SplitCounts(), []
        current, remaining = path, steps
        while 0 < remaining < self.nodes[current].steps:
            node = self.nodes[current]
            left, right = node.children
            left_steps = self.nodes[left].steps
            counts.descended += 1
            if remaining == left_steps:
                prefix, suffix = left, right
                break
            if remaining < left_steps:
                stack.append((False, right))
                current = left
            else:
                stack.append((True, left))
                current, remaining = right, remaining - left_steps
            counts.peak_stack = max(counts.peak_stack, len(stack))
        else:
            prefix, suffix = (0, current) if remaining == 0 else (current, 0)
        while stack:
            went_right, sibling = stack.pop()
            if went_right:
                prefix = self.concat(sibling, prefix)
            else:
                suffix = self.concat(suffix, sibling)
            counts.concat_calls += 1
        counts.new_paths = len(self.nodes) - before_paths
        counts.new_words = len(self.words.nodes) - before_words
        return prefix, suffix, counts

    def events(self, path):
        """Diagnostic original-step expansion; charged per visited occurrence."""
        self.node(path)
        stack = [path]
        while stack:
            node = self.nodes[stack.pop()]
            if not node.steps:
                continue
            if node.children is None:
                yield node.delta, self.words.nodes[node.word]
            else:
                stack.extend(reversed(node.children))


def from_rows(coords, destinations, labels, paths):
    """Dense fixture adapter. Only identical step certificates are coalesced."""
    result = []
    for x, y, label in zip(coords, destinations, labels, strict=True):
        delta, path = y - x, paths.leaf(y - x, label)
        if result and result[-1].hi == x and result[-1].word == path:
            old = result.pop()
            result.append(Band(old.lo, x + 1, delta, path))
        else:
            result.append(Band(x, x + 1, delta, path))
    return result


class BudgetWalker:
    """Consume a certified contracted directory for exactly k original steps.

    Start must belong to the retained domain. A final split can end outside it;
    that endpoint is returned, not silently made resumable in this directory.
    Interior path validity is the constructor's precondition. Validation here
    checks the directory and stored displacement/positive-progress summaries.
    """

    def __init__(self, bands, domain, paths):
        reference.sparse.validate(bands, domain, paths)
        if any(paths.node(b.word).steps < 1 or paths.node(b.word).delta != b.delta
               for b in bands):
            raise ValueError("invalid path summary for directory")
        self.bands, self.domain, self.paths = tuple(bands), domain, paths
        self.starts = [b.lo for b in bands]

    def walk(self, start, steps):
        if type(start) is not int or type(steps) is not int or steps < 0:
            raise ValueError("invalid coordinate or original-step budget")
        self.domain.rank(start)
        row, output, lookups, split = start, 0, 0, None
        while steps:
            band = self.bands[bisect.bisect_right(self.starts, row) - 1]
            path, node = band.word, self.paths.node(band.word)
            lookups += 1
            if steps < node.steps:
                path, _, split = self.paths.split(path, steps)
                node = self.paths.node(path)
            output = self.paths.concat(output, path)
            row += node.delta
            steps -= node.steps
        return row, output, {"lookups": lookups, "split": split}
