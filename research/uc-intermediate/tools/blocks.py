"""Loader for the uc-intermediate captures (analysis inputs only).

Captures are written once by ../harness (`capture CORPUS OUTDIR STEP OFFSET`) from the pinned
corpora and checked at extraction: L expands the front's own run records; T is the shipped Open
`invert_runs` output, equal to an independent psi walk, RLE1-decoded and CRC-checked; sa/lcp come
from the walk and Kasai (cyclic rotations).

ANALYSIS ORACLES: `T`, `sa`, `lcp` (and anything derived from them, e.g. isa, positions, LZ
parses) are never free to a decoder. A mechanism that uses one must charge its acquisition from
the runs and the primary row.

Conventions (checked at capture):
  F = sorted(L); psi[j] = L-row of F-row j's occurrence (stable); x_0 = p, x_{t+1} = psi[x_t]
  T[t] = F[x_t]; sa[x_t] = t; lf = psi^-1; L[i] = T[sa[i]-1 mod n]
Open's retained rows (LIMIT 16): rows of maximal L runs of width <= 16, plus the primary row.

Sets (env UC_DATA, default the session scratchpad):
  x1        all 233 Open blocks of corpora/wikidata.bz2 (ord 0..232); train = ord < 117, held = rest
  distinct  every 25th full block of corpora/wikidata-distinct.bz2; dev = ord % 50 == 0,
            held = ord % 50 == 25 (keep held untouched until a forecast is frozen)
"""
from __future__ import annotations

import os
import pathlib
from dataclasses import dataclass, field

import numpy as np

DATA = pathlib.Path(os.environ.get("UC_DATA", "/tmp/claude-0/s/999598212557/scratchpad/uc/data"))


def manifest(sset="x1"):
    rows = (DATA / sset / "manifest.tsv").read_text().splitlines()
    head = rows[0].split("\t")
    return [dict(zip(head, map(int, r.split("\t")))) for r in rows[1:]]


def ids(sset="x1"):
    return [m["ord"] for m in manifest(sset)]


def split(sset="x1"):
    i = ids(sset)
    if sset == "x1":
        return [x for x in i if x < 117], [x for x in i if x >= 117]
    return [x for x in i if x % 50 == 0], [x for x in i if x % 50 == 25]


@dataclass
class Block:
    sset: str
    id: int
    n: int
    p: int
    crc: int
    L: np.ndarray
    _cache: dict = field(default_factory=dict, repr=False)

    def _u32(self, ext):
        if ext not in self._cache:
            self._cache[ext] = np.fromfile(DATA / self.sset / f"b{self.id:04d}.{ext}", np.uint32).astype(np.int64)
        return self._cache[ext]

    @property
    def T(self):
        if "T" not in self._cache:
            self._cache["T"] = np.fromfile(DATA / self.sset / f"b{self.id:04d}.T", np.uint8)
        return self._cache["T"]

    @property
    def sa(self):
        return self._u32("sa")

    @property
    def lcp(self):
        return self._u32("lcp")

    def runs(self):
        """maximal L runs: (start, length, byte)"""
        if "runs" not in self._cache:
            L = self.L
            head = np.ones(self.n, bool)
            head[1:] = L[1:] != L[:-1]
            st = np.flatnonzero(head)
            ln = np.diff(np.append(st, self.n))
            self._cache["runs"] = (st, ln, L[st])
        return self._cache["runs"]

    def C(self):
        cnt = np.bincount(self.L, minlength=256)
        return np.concatenate(([0], np.cumsum(cnt)))[:256]

    def psi(self):
        if "psi" not in self._cache:
            self._cache["psi"] = np.argsort(self.L, kind="stable").astype(np.int64)
        return self._cache["psi"]

    def lf(self):
        if "lf" not in self._cache:
            psi = self.psi()
            lf = np.empty(self.n, np.int64)
            lf[psi] = np.arange(self.n)
            self._cache["lf"] = lf
        return self._cache["lf"]

    def F(self):
        return np.sort(self.L, kind="stable")

    def isa(self):
        if "isa" not in self._cache:
            isa = np.empty(self.n, np.int64)
            isa[self.sa] = np.arange(self.n)
            self._cache["isa"] = isa
        return self._cache["isa"]

    def open_retained(self, limit=16):
        """Open's retained rows: maximal runs of width <= limit, plus the primary"""
        st, ln, _ = self.runs()
        keep = np.repeat(ln <= limit, ln)
        keep[self.p] = True
        return keep

    def tour(self, mask):
        """retained rows in tour order, their times, return-word lengths"""
        rows = np.flatnonzero(mask)
        t = self.sa[rows]
        o = np.argsort(t, kind="stable")
        rows, t = rows[o], t[o]
        return rows, t, np.diff(np.append(t, self.n))


def load(i: int, sset="x1") -> Block:
    m = {x["ord"]: x for x in manifest(sset)}[i]
    L = np.fromfile(DATA / sset / f"b{i:04d}.L", np.uint8)
    assert len(L) == m["n"]
    return Block(sset, i, m["n"], m["primary"], m["crc"], L)


if __name__ == "__main__":
    for s in ("x1", "distinct"):
        man = manifest(s)
        tr, he = split(s)
        print(s, len(man), "blocks; split", len(tr), len(he), "; n", sum(m["n"] for m in man),
              "; runs", sum(m["runs"] for m in man))
    b = load(ids()[0])
    st, ln, _ = b.runs()
    keep = b.open_retained()
    print("block", b.id, "n", b.n, "r", len(st), "m", int(keep.sum()), "strips", int((ln > 16).sum()))
