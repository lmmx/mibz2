#!/usr/bin/env python3
"""spell_csp_possible.py: T.possible checks for the ClassTape representation (CSP). Run: python3 spell_csp_possible.py"""
import sys
sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/synth")
import tools as T

def classtape(env, b):
    # pi-coded tape: per visit (sign = LONG class, class index), with the class-ordered dictionary
    words, n = env["Tour"]
    dict_short = sorted({w for w in words if len(w) <= 16})
    dict_long = sorted({w for w in words if len(w) > 16})
    si = {w: i for i, w in enumerate(dict_short)}
    li = {w: -1 - i for i, w in enumerate(dict_long)}
    tape = tuple(2 * (li[w] if len(w) > 16 else si[w]) for w in words)
    return (tape, tuple(dict_short), tuple(dict_long), n)

def classbits(env, b):
    words, n = env["Tour"]
    return (tuple(len(w) > 16 for w in words), n)

def advonly(env, b):
    words, n = env["Tour"]
    return (tuple(len(w) for w in words), n)

ex = {"ClassTape": classtape, "ClassBits": classbits, "AdvOnly": advonly}
print("possible(ClassTape -> Output) =", T.possible(["ClassTape"], ["Output"], extra=ex))
print("possible(ClassBits -> Output) =", T.possible(["ClassBits"], ["Output"], extra=ex))
print("possible(AdvOnly -> Output) =", T.possible(["AdvOnly"], ["Output"], extra=ex))
print("possible(Tour -> ClassTape) =", T.possible(["Tour"], ["ClassTape"], extra=ex))
envs = T._small()
print("suite blocks:", len(envs), "max word length:", max(max((len(w) for w in e["Tour"][0]), default=0) for e, _ in envs))
