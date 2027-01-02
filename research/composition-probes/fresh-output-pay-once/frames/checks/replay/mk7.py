s=open('r6.c').read()
def rep(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
rep("int main(int ac, char **av) {",r'''// --- the pool as frames.rs and contiguous.rs have it: REAL=file of "lit mostq nq mostt nt p5 p8 p9" a job
typedef struct { long lit, mq, nq, mt, nt, p5, p8, p9; } RJ; static RJ rj[4096]; static int real_;
typedef struct { int *a, n; } V; static V stock, usedf[MAXW], sparef[MAXW], tapef[4096]; static long lastl[MAXW], lastf[MAXW]; static int restn, restmax, warmn[MAXW], minus_; static uint64_t shorted, frompool, newf;
static void vp(V *v, int x) { if (!v->a) v->a = malloc(4 << 16); if (v->n >= 65536) abort(); v->a[v->n++] = x; }
static void dead(V *d) { for (int i = 0; i < d->n; i++) vp(&stock, d->a[i]); d->n = 0; }
static void vdrain(V *v, int k) { memmove(v->a, v->a + k, (v->n - k) * 4); v->n -= k; }
static void swapf(V *done, V *u, V *sp, long likely, long most) { if (done) dead(done); if (u->n) abort(); if (likely > most) likely = most; if (likely < 0) likely = 0; int from = stock.n > likely ? stock.n - (int)likely : 0; for (int i = stock.n - 1; i >= from; i--) vp(u, stock.a[i]); stock.n = from;
    while (u->n + sp->n < most && restn < restmax) vp(sp, restn++);
    int sh = most > u->n + sp->n ? (int)(most - u->n - sp->n) : 0; if (sh > stock.n) { fprintf(stderr, "short\n"); abort(); } if (sh) { shorted++; for (int i = 0; i < sh; i++) vp(sp, stock.a[i]); vdrain(&stock, sh); } }
static void keepf(V *u, V *sp, int n) { if (n < u->n) { for (int i = u->n - 1; i >= n; i--) vp(&stock, u->a[i]); u->n = n; } else { int m = n - u->n; if (m > sp->n) abort(); newf += m; for (int i = 0; i < m; i++) vp(u, sp->a[i]); if (m) vdrain(sp, m); } }
static void r_front(int w, RJ *q) { long likely = lastf[w] + 32 + q->lit / 576 - lastl[w] / 576; lastl[w] = q->lit; swapf(0, &usedf[w], &sparef[w], likely, q->mq); }
static void r_fronted(int w, RJ *q) { keepf(&usedf[w], &sparef[w], (int)q->nq); lastf[w] = q->nq; }
static void r_wired(int w, RJ *q, V *t) { t->n = 0; swapf(&usedf[w], t, &sparef[w], q->mt, q->mt); warmn[w] = t->n; int from = sparef[w].n - (int)(q->mt - t->n); for (int i = from; i < sparef[w].n; i++) vp(t, sparef[w].a[i]); sparef[w].n = from; }
static void r_taped(int w, RJ *q, V *t) { int k = warmn[w] > q->nt ? warmn[w] : (int)q->nt; for (int i = k; i < t->n; i++) vp(&sparef[w], t->a[i]); if (t->n > k) t->n = k; keepf(t, &sparef[w], (int)q->nt); }
int main(int ac, char **av) {''')
rep("    static int slot[MAXW][NU]; for","""    if (getenv("REAL")) { FILE *f = fopen(getenv("REAL"), "r"); if (!f) return 11; real_ = 1; for (int i = 0; i < nb; i++) if (fscanf(f, "%ld %ld %ld %ld %ld %ld %ld %ld", &rj[i].lit, &rj[i].mq, &rj[i].nq, &rj[i].mt, &rj[i].nt, &rj[i].p5, &rj[i].p8, &rj[i].p9) != 8) return 12; fclose(f); restmax = W * ((900016) / 2048 + 257) + (W * 5) * (900000 * 27 / 100 / 1024 + 98); }
    static int slot[MAXW][NU]; for""")
rep("            if (swp && swm == 2) continue;\n            if (x->job == 1 && early","""            RJ *q_ = &rj[JOB(x->blk)]; if (real_ && x->job == 1 && q_->nq > 0) { if ((long)x->at == q_->p5) r_front(w, q_); if ((long)x->at == q_->p8) r_fronted(w, q_); if ((long)x->at == q_->p9) r_wired(w, q_, &tapef[x->blk % 4096]); }
            if (swp && swm == 2) continue;\n            if (x->job == 1 && early""")
rep("int fu_ = frames ? fu(cl, l, &fo) : 0; if (fu_ && G[fu_]) {","""int fu_ = frames ? fu(cl, l, &fo) : 0; int fid = -1;
                if (real_ && fu_ == 2 && q_->nq > 0 && x->job == 1 && (long)x->at >= q_->p5) { int q = (int)(fo / 32); if (q < q_->nq) fid = q < usedf[w].n ? usedf[w].a[q] : sparef[w].a[q - usedf[w].n]; }
                if (real_ && fu_ == 6) { V *t = &tapef[x->blk % 4096]; int q = (int)(fo / 32); if (g->full && q_->nt > 0 && (x->job == 2 || (long)x->at >= q_->p9) && q < q_->nt) fid = t->a[q]; else fu_ = 0; }
                if (fid >= 0) { uint64_t ad = (uint64_t)fid * 32 + fo % 32; l = SHARED << 58 | ((1ull << 20) + (15ull << 12)) << 32 | ad; uint64_t h = mix(l >> 6) & ((1 << 26) - 1);
                    if (!seen[h]) { seen[h] = 1; pages++; allp++; pun[fu_]++; t += 5308 * sp[w]; for (int j = 0; j < 64; j++) shr(core[w], (l & ~63ull) | j, 1); }
                    lv = shr(core[w], l, d); gacc[fu_][lv] += on; t += (lv == 0 ? 0 : lv == 1 ? 4 : lv == 2 ? 8 : lv == 3 ? 25 : 20) * sp[w]; c[x->job - 1][cl][lv]++; continue; }
                if (fu_ && G[fu_]) {""")
rep("        if (x->at < x->end) continue; if (frames","""        if (x->at < x->end) continue; if (real_) { RJ *q_ = &rj[JOB(x->blk)]; V *t_ = &tapef[x->blk % 4096]; if (x->job == 1) { if (q_->nt > 0) r_taped(w, q_, t_); dead(&usedf[w]); } else if (q_->nt > 0) dead(t_); }
        if (frames""")
rep("    if (stage && ev(\"DETAIL\", 0))","    if (real_) printf(\"    real pool: rest lent %d of %d, taken past the likely %lu, stock %d, oldest used as spare %lu times\\n\", restn, restmax, newf, stock.n, shorted);\n    if (stage && ev(\"DETAIL\", 0))")
open('r7.c','w').write(s)
