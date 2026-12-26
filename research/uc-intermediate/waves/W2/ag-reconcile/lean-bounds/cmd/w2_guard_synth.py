"""Reconcile: write the checkpoint's adversarial and Lean witnesses (and scaled versions with V >= 256, so that
guards deeper than the consumer's V gate are exercised) in the W2 synth format (manifest.tsv, bNNNN.L, bNNNN.T),
then W2's own checked constructor (fk2) and checked consumer (ck) are run on them by w2_guard_run.py.
T is the W2 reference decode (n psi steps from p, wrapping on p's cycle; equal rotations by index).
usage: python3 w2_guard_synth.py OUTDIR"""
import os, random, sys
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import adversarial_census as AC   # reconcile copy of the checkpoint's script (bwt_from_text, case builders)

def ref_decode(L, p):
    n = len(L)
    Lb = np.frombuffer(L, dtype=np.uint8)
    psi = np.argsort(Lb, kind="stable"); F = Lb[psi]
    out = np.empty(n, np.uint8); x = p
    for t in range(n):
        out[t] = F[x]; x = psi[x]
    return out.tobytes()

def cycles(L):
    if not L: return 0
    Lb = np.frombuffer(L, dtype=np.uint8); psi = np.argsort(Lb, kind="stable")
    seen = np.zeros(len(L), bool); c = 0
    for s in range(len(L)):
        if not seen[s]:
            c += 1; x = s
            while not seen[x]: seen[x] = True; x = psi[x]
    return c

def ebwt(strings):
    """Extended BWT of a set of primitive strings (omega-order); returns L and the row of strings[0]'s rotation 0."""
    K = sum(len(s) for s in strings)
    rows = []
    for si, s in enumerate(strings):
        for i in range(len(s)):
            rot = s[i:] + s[:i]
            key = (rot * (K // len(s) + 2))[:K]
            rows.append((key, si, i))
    rows.sort(key=lambda t: (t[0], t[1], t[2]))
    L = bytes(strings[si][(i - 1) % len(strings[si])] for _, si, i in rows)
    p = next(k for k, (_, si, i) in enumerate(rows) if si == 0 and i == 0)
    return L, p

def main():
    out = os.path.join(sys.argv[1], "synth"); os.makedirs(out, exist_ok=True)
    cases = {}; desc = {}
    # ---- checkpoint adversarial_census.py cases, rebuilt with its own code and seed ----
    rng = random.Random(42); comma = {44}
    prose = b"To be or not to be; that is the question whether tis nobler in the mind to suffer." * 8 + b"!"
    cases[1] = AC.bwt_from_text(prose); desc[1] = "ckpt non_json_absent_sep"
    bin_blob = bytes(rng.randrange(256) for _ in range(4000)); cases[2] = AC.bwt_from_text(bin_blob); desc[2] = "ckpt random_binary_00_ff"
    text_rep = (b"alpha beta gamma delta; " * 20 + b"alpha beta,gamma delta\n") * 10 + b"!"
    cases[3] = AC.bwt_from_text(text_rep); desc[3] = "ckpt non_json_text_with_comma"
    cd = b",".join(bytes(rng.choice(b"abcd") for _ in range(rng.randint(1, 3))) for _ in range(1500)) + b","
    cases[4] = AC.bwt_from_text(cd); desc[4] = "ckpt comma_dense_high_fanout (n 4473)"
    cases[5] = (b"," * 500, 0); desc[5] = "ckpt all_comma_periodic"
    cases[6] = AC.bwt_from_text(b"The quick brown fox jumps over the lazy dog 0123456789!"); desc[6] = "ckpt all_sep_valid_cycle (run under ',' here)"
    cases[7] = (b"bb,,aa", 0); desc[7] = "ckpt periodic_sum_eq_n = Lean CE1 (valid periodic ',ab,ab')"
    cases[8] = (b",ab", 1); desc[8] = "ckpt hidden_disjoint_cycle = Lean CE2 (not a block-sort output)"
    cases[9] = AC.bwt_from_text(b"alpha beta,gamma delta\n" * 10); desc[9] = "ckpt periodic_text_refused"
    cases[10] = AC.bwt_from_text(b"abc,,,,def,,,,ghi,"); desc[10] = "ckpt comma_run_cross_word"
    cases[11] = (b"", 0); desc[11] = "ckpt empty_input"
    cases[12] = (b"a,", 2); desc[12] = "ckpt bad_primary (p = n)"
    lw = b"".join(bytes([65 + (i * 7 + (i >> 3)) % 26]) for i in range(3000)) + b",a,b,c,"
    cases[13] = AC.bwt_from_text(lw); desc[13] = "ckpt adversarial_long_word"
    # ---- Lean runAllChecks / CE3 / CE4 texts not already above ----
    for k, (lbl, t) in enumerate([("json_comma", b'{"a":1,"b":2,"c":1},'), ("all_sep_periodic ',,,,,,,,'", b",,,,,,,,"),
                                   ("single_nonsep 'a'", b"a"), ("repeated_words", b"ab,ab,ab,cd,cd,ef,"),
                                   ("runs_and_seps", b"aaaabbbbccccdddd,,,,"), ("p_extra_prefix 'ab,abx,'", b"ab,abx,"),
                                   ("CE3 'x,abx,ab'", b"x,abx,ab"), ("CE4 'ab,aa:ab,ac:ab,ad,'", b"ab,aa:ab,ac:ab,ad,"),
                                   ("binary_00_ff", bytes([0, 1, 255, 44, 128, 0, 255, 44, 127, 44, 1, 2, 3, 254, 44]))]):
        cases[20 + k] = AC.bwt_from_text(t); desc[20 + k] = "lean " + lbl
    # ---- scaled witnesses (V >= 256) ----
    r2 = random.Random(7)
    wordsA = b",".join(bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(1100)) + b","
    B = bytes(r2.choice(b"pqrstuvw") for _ in range(211))
    cases[40] = ebwt([wordsA, B]); desc[40] = f"scaled CE2: eBWT{{A {len(wordsA)} B with commas, B 211 B without}}: hidden cycle with no X row, Psi_X single-cycle on X"
    wordsA2 = b",".join(bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(900)) + b","
    wordsB2 = b",".join(bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(300)) + b","
    cases[41] = ebwt([wordsA2, wordsB2]); desc[41] = "scaled CE1-like: eBWT of two comma texts: two cycles, both hold X rows, sum tau == n"
    cases[42] = AC.bwt_from_text(b",ab" * 2000); desc[42] = "scaled CE1: valid periodic (',ab') x 2000: 2000 cycles, sum tau == n"
    ws = [b"abx", b"abxy", b"ab" + bytes([r2.choice(b"cdefg")]), b"q" + bytes(r2.choice(b"abxyz") for _ in range(r2.randint(0, 5)))]
    t43 = b",".join(r2.choice(ws) for _ in range(4000)) + b",ab"
    cases[43] = AC.bwt_from_text(t43); desc[43] = "scaled CE3: comma words, text ends with 'ab' (strict prefix of 'abx,' 'abxy,' ...): p_extra"
    t44 = b",".join(bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(2000)) + b",,,,\x05" + b",".join(bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(2000)) + b","
    cases[44] = AC.bwt_from_text(t44); desc[44] = "scaled comma_run_cross_word: BWT-level ',,,,' + count byte 5 (pre-RLE1 9 commas)"
    t45 = b",".join((b"qqqq," if r2.random() < 0.1 else b"") + bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(3000)) + b","
    cases[45] = AC.bwt_from_text(t45); desc[45] = "scaled RLE1: 'qqqq' + count byte 44 (',') ending a word (count byte acts as separator)"
    t46 = b",".join(bytes(r2.choice(b"abcdefgh") for _ in range(r2.randint(1, 9))) for _ in range(3000)) + b",,,"
    cases[46] = AC.bwt_from_text(t46); desc[46] = "scaled: three commas at the end of T (cyclic wrap into T[0]; G1* conservative case)"
    with open(os.path.join(out, "manifest.tsv"), "w") as m:
        m.write("ord\tidx\tn\tprimary\tcrc\truns\trecords\n")
        for i, (L, p) in sorted(cases.items()):
            n = len(L)
            T = ref_decode(L, p) if 0 <= p < n else bytes(n)
            open(os.path.join(out, f"b{i:04d}.L"), "wb").write(L)
            open(os.path.join(out, f"b{i:04d}.T"), "wb").write(T)
            r = (1 + sum(1 for j in range(1, n) if L[j] != L[j - 1])) if n else 0
            V = sum(1 for j in range(n) if L[j] == 44 or j == p)
            m.write(f"{i}\t{i}\t{n}\t{p}\t0\t{r}\t0\n")
            print(f"case {i}: n {n} p {p} r {r} V {V} psi-cycles {cycles(L)} :: {desc[i]}", flush=True)

if __name__ == "__main__":
    main()
