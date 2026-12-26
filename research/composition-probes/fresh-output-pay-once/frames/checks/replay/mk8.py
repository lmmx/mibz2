s=open('r7.c').read()
def rep(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
rep("static int acc(int w, uint64_t l, int d) {","""static int pfd, nopf = 1; static uint64_t pfn; // PF: lines ahead of an ascending pair of L2 misses, in the same 4 KiB, into L3
static int acc(int w, uint64_t l, int d) {""")
rep("lv = 3; l3in(l); } ins(&L2[w], l, 0, &v, &vd); if (v && vd) down(w, 2, v - 1); }","lv = 3; l3in(l); } ins(&L2[w], l, 0, &v, &vd); if (v && vd) down(w, 2, v - 1);\n        if (pfd && !nopf && (l & 63) && find(&L2[w], l - 1) >= 0) for (int k = 1; k <= pfd && (l + k & 63); k++) if (find(&L3, l + k) < 0) { l3in(l + k); pfn++; } }")
rep("            if (swp && swm == 2) continue;\n","            nopf = swp || cl == OUT || cl == INPUT;\n            if (swp && swm == 2) continue;\n")
rep("for (int j = 0; j < 64; j++) shr(core[w], (l & ~63ull) | j, 1);","int np_ = nopf; nopf = 1; for (int j = 0; j < 64; j++) shr(core[w], (l & ~63ull) | j, 1); nopf = np_;",3)
rep("for (int j = 0; j < 64; j++) sh ? shr(core[w], (l & ~63ull) | j, 1) : acc(core[w], (l & ~63ull) | j, 1);","int np_ = nopf; nopf = 1; for (int j = 0; j < 64; j++) sh ? shr(core[w], (l & ~63ull) | j, 1) : acc(core[w], (l & ~63ull) | j, 1); nopf = np_;")
rep("    POL = (int)ev(\"POL\", 0);","    pfd = (int)ev(\"PF\", 0); POL = (int)ev(\"POL\", 0);")
rep("on = 1; w0 = wb;","on = 1; pfn = 0; w0 = wb;")
rep('    printf("FILL a block','    printf("PREFETCH %d ahead: %.0f lines read a block\\n", pfd, (double)pfn / N); printf("FILL a block')
open('r8.c','w').write(s)
