#!/usr/bin/env python3
"""A replay of each 0.5.42 route's own scheduling, block by block (README.md).

Three engines, as the source has them at v0.5.42:

- `stream`: src/parallel.rs. One scanner issues blocks in order into a window of 4 a worker; workers
  take them first in, first out; the caller takes them in order. Past 12 MiB decoded and unread, the
  scanner stops at `workers + 2` blocks ahead and a worker holds any block past that floor.
- `pool`: src/pooled/par_fused.rs. A parallel search for block starts, then whole blocks claimed in
  order by the background workers, and by the caller whenever the next block is not ready.
- `direct`: src/placed/contiguous.rs. The same search, then whole blocks in two parts: the plan,
  after which a block whose predecessors are all planned writes straight to the output, and the finish.
  A plan whose turn has not come leaves its finish to whichever worker is free next.

Times are ms. A replay returns the wall, every thread's busy time, and every thread's idle time by reason.
"""
import collections
import heapq
from dataclasses import dataclass, field

# src/parallel.rs (`READY_BYTES`, `with_inverse_capped`) and src/pooled/par_fused.rs
STREAM_READY, POOL_READY, AHEAD = 12 << 20, 32 << 20, 4


@dataclass
class Block:
    scan: float  # the serial read of its symbols (stream only; elsewhere part of `plan`)
    plan: float  # everything up to its exact length
    finish: float  # the rest
    consume: float  # the caller's reading or copying of it
    out: int


@dataclass
class Run:
    wall: float
    busy: collections.Counter = field(default_factory=collections.Counter)  # by role
    idle: collections.Counter = field(default_factory=collections.Counter)  # by (role, reason)
    threads: int = 0


class _Clock:
    """Threads as generators: each yields ("work", ms, role) or ("wait", ready(), role, reason())."""

    def __init__(self):
        self.now, self.heap, self.seq, self.waiting, self.run = 0.0, [], 0, [], Run(0.0)

    def add(self, thread):
        self.run.threads += 1
        self._step(thread)

    def _step(self, thread):
        for what in thread:
            if what[0] == "work":
                _, ms, role = what
                self.run.busy[role] += ms
                self.seq += 1
                heapq.heappush(self.heap, (self.now + ms, self.seq, thread))
                return
            _, ready, role, reason = what
            if not ready():
                self.waiting.append([self.now, thread, ready, role, reason])
                return

    def _wake(self):
        again = True
        while again:
            again = False
            for w in list(self.waiting):
                if w[2]():
                    self.waiting.remove(w)
                    self._step(w[1])
                    again = True

    def go(self):
        self._wake()
        while self.heap:
            then, _, thread = heapq.heappop(self.heap)
            for w in self.waiting:  # charged by what held the thread over this interval
                self.run.idle[w[3], w[4]()] += then - self.now
            self.now = then
            self._step(thread)
            self._wake()
        if self.waiting:
            raise RuntimeError("the replay stopped with threads waiting")
        self.run.wall = self.now
        return self.run


def stream(blocks, workers):
    c, n = _Clock(), len(blocks)
    slots, floor = AHEAD * workers, workers + 2
    s = {"issued": 0, "taken": 0, "ready": {}, "bytes": 0, "scanned": False}
    queue = collections.deque()

    def scanner():
        for i, b in enumerate(blocks):
            yield "wait", lambda: not (s["issued"] - s["taken"] >= slots or (s["bytes"] >= STREAM_READY and s["issued"] - s["taken"] >= floor)), "scanner", lambda: "window"
            yield "work", b.scan, "scanner"
            s["issued"] += 1
            queue.append(i)
        s["scanned"] = True

    def worker():
        while True:
            yield "wait", lambda: queue or s["scanned"], "worker", lambda: "no block scanned"
            if not queue:
                left = lambda: s["taken"] == n  # noqa: E731
                yield "wait", left, "worker", lambda: "no block left"
                return
            i = queue.popleft()
            yield "wait", lambda: s["bytes"] < STREAM_READY or i < s["taken"] + floor, "worker", lambda: "unread output"
            yield "work", blocks[i].plan + blocks[i].finish, "worker"
            s["ready"][i] = True
            s["bytes"] += blocks[i].out

    def caller():
        for i, b in enumerate(blocks):
            yield "wait", lambda: i in s["ready"], "consumer", lambda: "next block"
            s["taken"] += 1
            s["bytes"] -= b.out
            yield "work", b.consume, "consumer"

    for t in (scanner(), *(worker() for _ in range(workers)), caller()):
        c.add(t)
    return c.go()


def pool(blocks, workers):
    c, n, cores = _Clock(), len(blocks), workers + 1
    window, floor = max(AHEAD * cores, 4), min(cores + 4, AHEAD * cores)
    s = {"next": 0, "base": 0, "ready": set(), "bytes": 0}

    def can():
        ahead = s["next"] - s["base"]
        return s["next"] < n and ahead < window and (ahead < floor or s["bytes"] < POOL_READY)

    def decode(i, role):
        b = blocks[i]
        yield "work", b.scan + b.plan + b.finish, role
        s["ready"].add(i)
        s["bytes"] += b.out

    def worker():
        while True:
            yield "wait", lambda: can() or s["next"] >= n, "worker", lambda: "window" if s["next"] - s["base"] >= window else "unread output"
            if s["next"] >= n:
                yield "wait", lambda: s["base"] == n, "worker", lambda: "no block left"
                return
            i = s["next"]
            s["next"] += 1
            yield from decode(i, "worker")

    def caller():
        for i, b in enumerate(blocks):
            while i not in s["ready"]:
                if can():
                    j = s["next"]
                    s["next"] += 1
                    yield from decode(j, "consumer, decoding")
                else:
                    yield "wait", lambda: i in s["ready"], "consumer", lambda: "next block"
            s["ready"].discard(i)
            s["bytes"] -= b.out
            s["base"] = i + 1
            yield "work", b.consume, "consumer"

    for t in (*(worker() for _ in range(workers)), caller()):
        c.add(t)
    return c.go()


def direct(blocks, workers):
    c, n = _Clock(), len(blocks)
    window = AHEAD * workers
    s = {"next": 0, "front": 0}
    planned, finish = set(), collections.deque()

    def drain():
        while s["front"] in planned:
            planned.discard(s["front"])
            finish.append(s["front"])
            s["front"] += 1

    def worker():
        while True:
            yield "wait", lambda: finish or s["front"] == n or (s["next"] < n and s["next"] - s["front"] < window), "worker", lambda: "window" if s["next"] < n else "no block left"
            if finish:
                yield "work", blocks[finish.popleft()].finish, "worker"
            elif s["front"] == n:
                return
            else:
                i = s["next"]
                s["next"] += 1
                yield "work", blocks[i].scan + blocks[i].plan, "worker"
                drain()
                if i == s["front"]:
                    s["front"] += 1
                    drain()
                    yield "work", blocks[i].finish, "worker"
                else:
                    planned.add(i)

    for _ in range(workers):
        c.add(worker())
    return c.go()


ENGINES = {"stream": stream, "pool": pool, "direct": direct}


def topology(contract: str, threads: int) -> tuple[str, int]:
    """The engine and its workers on ten shared two-thread cores (`topology.rs` asks the release)."""
    spread = {10: 6, 12: 7}.get(threads, 8 if threads > 10 else threads)
    if contract == "whole" and threads >= 10:
        return "direct", 10
    if contract == "memory" and threads >= 8:
        return "pool", 9
    if contract == "memory" and threads in (2, 3):
        return "pool", threads
    return "stream", spread
