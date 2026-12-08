#!/usr/bin/env python3
"""Stateful output selection on an append-only RLE1 encoded-word DAG."""
from __future__ import annotations

import importlib.util
import sys
from dataclasses import dataclass
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[2] / 'composition-probes/rle1-boundary-summary/probe.py'
spec = importlib.util.spec_from_file_location('rle1_boundary_reference', SOURCE)
assert spec and spec.loader
transfer = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = transfer
spec.loader.exec_module(transfer)


@dataclass(frozen=True)
class Node:
    size: int
    height: int
    summary: transfer.Summary
    byte: int | None = None
    left: int | None = None
    right: int | None = None


@dataclass(frozen=True)
class Selection:
    byte: int
    event: int
    within: int
    event_length: int
    terminal: bool
    descents: int


class Arena:
    """Only earlier node IDs are accepted, so cycles cannot be constructed."""

    def __init__(self):
        self._nodes = [Node(0, 0, transfer.Summary(None, ()))]
        self._leaves: dict[int, int] = {}
        self._pairs: dict[tuple[int, int], int] = {}

    def node(self, index: int) -> Node:
        if type(index) is not int or not 0 <= index < len(self._nodes):
            raise ValueError('invalid node ID')
        return self._nodes[index]

    @property
    def node_count(self) -> int:
        return len(self._nodes)

    def literal(self, byte: int) -> int:
        if type(byte) is not int or not 0 <= byte <= 255:
            raise ValueError('invalid byte')
        if byte not in self._leaves:
            self._leaves[byte] = len(self._nodes)
            self._nodes.append(Node(1, 1, transfer.summarize(bytes([byte]))[0], byte=byte))
        return self._leaves[byte]

    def concat(self, left: int, right: int) -> int:
        a, b = self.node(left), self.node(right)
        if not a.size:
            return right
        if not b.size:
            return left
        key = (left, right)
        if key not in self._pairs:
            self._pairs[key] = len(self._nodes)
            self._nodes.append(Node(a.size + b.size, max(a.height, b.height) + 1,
                                    transfer.compose(a.summary, b.summary), left=left, right=right))
        return self._pairs[key]

    def repeat(self, root: int, count: int) -> int:
        self.node(root)
        if type(count) is not int or count < 0:
            raise ValueError('invalid repetition count')
        result = 0
        while count:
            if count & 1:
                result = self.concat(result, root)
            count >>= 1
            if count:
                root = self.concat(root, root)
        return result

    def from_bytes(self, data: bytes, association: str = 'balanced') -> int:
        if association not in ('balanced', 'left', 'right'):
            raise ValueError('unknown association')
        level = [self.literal(byte) for byte in data]
        if association == 'left':
            result = 0
            for leaf in level:
                result = self.concat(result, leaf)
            return result
        if association == 'right':
            result = 0
            for leaf in reversed(level):
                result = self.concat(leaf, result)
            return result
        while len(level) > 1:
            level = [self.concat(level[i], level[i + 1]) if i + 1 < len(level) else level[i]
                     for i in range(0, len(level), 2)]
        return level[0] if level else 0

    def outcome(self, root: int) -> tuple[int, str | None]:
        state, emitted = self.node(root).summary.apply(transfer.EMPTY)
        error = 'RunUnfinished' if state.pending == 4 else None
        return emitted + (0 if error else state.pending), error

    def select(self, root: int, offset: int) -> Selection:
        """Select one byte; event denotes the encoded byte that causes its flush."""
        node = self.node(root)
        end, body = node.summary.apply(transfer.EMPTY)
        tail = end.pending if end.pending < 4 else 0
        if type(offset) is not int or not 0 <= offset < body + tail:
            raise ValueError('decoded offset outside partial output')
        if offset >= body:
            return Selection(end.byte, node.size, offset - body, tail, True, 0)
        state = transfer.EMPTY
        event = 0
        descents = 0
        while node.byte is None:
            assert node.left is not None and node.right is not None
            left = self.node(node.left)
            middle, length = left.summary.apply(state)
            descents += 1
            if offset < length:
                node = left
            else:
                offset -= length
                event += left.size
                state = middle
                node = self.node(node.right)
        _, value, count = transfer.step(state, node.byte)
        assert 0 <= offset < count
        return Selection(value, event, offset, count, False, descents)

    def fragments(self, root: int, begin: int, end: int):
        """Yield (byte, copies, event, within, terminal) for an output interval."""
        length, _ = self.outcome(root)
        if type(begin) is not int or type(end) is not int or not 0 <= begin <= end <= length:
            raise ValueError('invalid decoded range')
        while begin < end:
            selected = self.select(root, begin)
            copies = min(end - begin, selected.event_length - selected.within)
            yield selected.byte, copies, selected.event, selected.within, selected.terminal
            begin += copies

    def emit(self, root: int, begin: int, end: int) -> bytes:
        return b''.join(bytes([byte]) * copies
                        for byte, copies, _, _, _ in self.fragments(root, begin, end))
