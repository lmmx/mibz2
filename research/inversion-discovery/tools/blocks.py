"""Shared immutable captures of the 233 Open-routed Wikidata blocks (research/inversion-discovery).

Build-free analysis helpers. The captures were written once by harness/ (`extract`), from the pinned
corpus (bench/wikidata.json, SHA-256 82f65ace...) with every block checked: L expands Open's own run
records, T is Open's `invert_runs` output (RLE1 then CRC checked), sa/lcp are from the walk and Kasai.

ANALYSIS ONLY. `sa`, `lcp`, `T` are oracle quantities: a decoder never has them for free. Any mechanism
that consumes one must charge the operations that would produce it from runs and the primary row.

Conventions (verified at extraction):
  F = sorted(L); psi[j] = L row of F row j's occurrence (stable);  x_0 = primary, x_{t+1} = psi[x_t]
  T[t] = F[x_t];  sa[x_t] = t  (time of a row);  lf = inverse of psi;  L[i] = T[sa[i] - 1 mod n]
  lcp[row] = common prefix of rotations at rows row-1 and row (0 at row 0), cyclic, capped at n.
Open's retained rows (LIMIT 16): rows of maximal L runs of width <= 16, plus the primary row (the mark).

    import sys; sys.path.insert(0, "research/inversion-discovery/tools"); import blocks as B
    b = B.load(B.ids()[0]); b.L, b.T, b.sa, b.lcp, b.n, b.p
"""
from __future__ import annotations

import os
import pathlib
from dataclasses import dataclass, field

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
DATA = pathlib.Path(os.environ.get("INVERSION_DATA", ROOT / "data" / "wikidata"))


def manifest():
    rows = (DATA / "manifest.tsv").read_text().splitlines()
    head = rows[0].split("\t")
    return [dict(zip(head, map(int, r.split("\t")))) for r in rows[1:]]


def ids():
    return [m["id"] for m in manifest()]


def split():
    """The cost map's convention: first 117 Open blocks fit/train, remaining 116 held out."""
    i = ids()
    return i[:117], i[117:]


@dataclass
class Block:
    id: int
    n: int
    p: int
    crc: int
    L: np.ndarray
    T: np.ndarray
    sa: np.ndarray
    lcp: np.ndarray
    _cache: dict = field(default_factory=dict, repr=False)

    # ---- derived, cached -------------------------------------------------------------
    def runs(self):
        """maximal L runs: (start, length, byte) arrays"""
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
        """boolean mask of Open's retained rows: maximal runs of width <= limit, plus the primary"""
        st, ln, _ = self.runs()
        keep = np.repeat(ln <= limit, ln)
        keep[self.p] = True
        return keep

    def tour(self, mask):
        """retained rows in tour (time) order, their times, and return-word lengths (forward)"""
        rows = np.flatnonzero(mask)
        t = self.sa[rows].astype(np.int64)
        o = np.argsort(t, kind="stable")
        rows, t = rows[o], t[o]
        lens = np.diff(np.append(t, self.n))
        return rows, t, lens


def load(i: int) -> Block:
    m = {x["id"]: x for x in manifest()}[i]
    stem = DATA / f"b{i:03d}"
    n = m["n"]
    L = np.fromfile(f"{stem}.L", np.uint8)
    T = np.fromfile(f"{stem}.T", np.uint8)
    sa = np.fromfile(f"{stem}.sa", "<u4")
    lcp = np.fromfile(f"{stem}.lcp", "<u4")
    assert len(L) == len(T) == len(sa) == len(lcp) == n
    return Block(i, n, m["primary"], m["crc"], L, T, sa, lcp)


def plain_inverse(L: np.ndarray, p: int) -> np.ndarray:
    """reference inverse (slow path, numpy): T[t] = F[x_t]"""
    psi = np.argsort(L, kind="stable")
    F = np.sort(L, kind="stable")
    n = len(L)
    out = np.empty(n, np.uint8)
    x = p
    for t in range(n):
        out[t] = F[x]
        x = psi[x]
    return out


if __name__ == "__main__":
    # self-test against the cost map's census (block-costs.tsv m column)
    import csv

    costs = {}
    with open(ROOT.parents[0] / "cost-map/results/block-costs.tsv") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            costs[int(r["block"])] = r
    bad = 0
    tot = dict(n=0, r=0, m=0)
    for k, i in enumerate(ids()):
        b = load(i)
        if k < 3:
            assert (b.L[(b.isa()[(np.arange(b.n) + 1) % b.n])] == b.T).all()
        st, ln, _ = b.runs()
        m = int(b.open_retained().sum())
        tot["n"] += b.n
        tot["r"] += len(st)
        tot["m"] += m
        if m != int(costs[i]["m"]):
            bad += 1
            if bad <= 5:
                print("m mismatch", i, m, costs[i]["m"])
    print(tot, "mismatches", bad)
