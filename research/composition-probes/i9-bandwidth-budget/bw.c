// i9 sustainable-bandwidth calibration (decoder-composition--i9-bandwidth-budget).
//
// One process measures the whole frozen grid, so allocation and page faulting happen once:
// kernels x thread counts x rounds, each round in a fresh seeded order. Every cell spawns its
// threads unpinned (as the decoder runs), releases them through one barrier, and is timed from
// the earliest thread start to the latest thread end (CLOCK_MONOTONIC). One JSON line per cell.
//
// Kernels (each thread owns its own region of MIB_PER_THREAD MiB, far larger than the 20 MiB L3):
//   read     16-byte loads XOR-folded into four accumulators (logical bytes = bytes read)
//   write    ordinary 16-byte stores (write-allocate: DRAM sees a read and a write per line)
//   ntwrite  non-temporal 16-byte stores + sfence (no read for ownership)
//   copy     ordinary loads and stores, first half to second half (logical = read + written)
//   ntcopy   ordinary loads, non-temporal stores
//   memcpy   glibc memcpy, first half to second half (its own large-copy strategy)
//   chaseK   K independent dependent pointer chases along one random single cycle over the
//            region's 64-byte lines (Sattolo), a fixed number of accesses per thread; logical
//            bytes = 64 x accesses
//
// SSE2 only: every x86-64 has it and it reaches DRAM bandwidth; no runtime dispatch, no unsafe Rust.
// Build: cc -O2 -Wall -Wextra -pthread -o bw bw.c
// Usage: bw SELFTEST | bw RUN <mib_per_thread> <stream_gib_per_cell> <chase_accesses_log2>
//                             <rounds> <seed> <threads,...> <kernels,...>

#define _GNU_SOURCE
#include <emmintrin.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>

#define LINE 64

static double now(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec + 1e-9 * (double)ts.tv_nsec;
}

static uint64_t rng_state;
static uint64_t rng(void) {  // splitmix64
    uint64_t z = (rng_state += 0x9E3779B97F4A7C15ull);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBull;
    return z ^ (z >> 31);
}

static void die(const char *m) {
    fprintf(stderr, "bw: %s\n", m);
    exit(2);
}

// ---------------------------------------------------------------- kernels over [p, p + n)

static uint64_t k_read(const char *p, size_t n) {
    __m128i a = _mm_setzero_si128(), b = a, c = a, d = a;
    for (size_t i = 0; i < n; i += LINE) {
        a = _mm_xor_si128(a, _mm_load_si128((const __m128i *)(p + i)));
        b = _mm_xor_si128(b, _mm_load_si128((const __m128i *)(p + i + 16)));
        c = _mm_xor_si128(c, _mm_load_si128((const __m128i *)(p + i + 32)));
        d = _mm_xor_si128(d, _mm_load_si128((const __m128i *)(p + i + 48)));
    }
    a = _mm_xor_si128(_mm_xor_si128(a, b), _mm_xor_si128(c, d));
    uint64_t out[2];
    _mm_storeu_si128((__m128i *)out, a);
    return out[0] ^ out[1];
}

static void k_write(char *p, size_t n, uint64_t v) {
    __m128i x = _mm_set1_epi64x((long long)v);
    for (size_t i = 0; i < n; i += LINE) {
        _mm_store_si128((__m128i *)(p + i), x);
        _mm_store_si128((__m128i *)(p + i + 16), x);
        _mm_store_si128((__m128i *)(p + i + 32), x);
        _mm_store_si128((__m128i *)(p + i + 48), x);
    }
}

static void k_ntwrite(char *p, size_t n, uint64_t v) {
    __m128i x = _mm_set1_epi64x((long long)v);
    for (size_t i = 0; i < n; i += LINE) {
        _mm_stream_si128((__m128i *)(p + i), x);
        _mm_stream_si128((__m128i *)(p + i + 16), x);
        _mm_stream_si128((__m128i *)(p + i + 32), x);
        _mm_stream_si128((__m128i *)(p + i + 48), x);
    }
    _mm_sfence();
}

static void k_copy(char *dst, const char *src, size_t n) {
    for (size_t i = 0; i < n; i += LINE) {
        __m128i a = _mm_load_si128((const __m128i *)(src + i));
        __m128i b = _mm_load_si128((const __m128i *)(src + i + 16));
        __m128i c = _mm_load_si128((const __m128i *)(src + i + 32));
        __m128i d = _mm_load_si128((const __m128i *)(src + i + 48));
        _mm_store_si128((__m128i *)(dst + i), a);
        _mm_store_si128((__m128i *)(dst + i + 16), b);
        _mm_store_si128((__m128i *)(dst + i + 32), c);
        _mm_store_si128((__m128i *)(dst + i + 48), d);
    }
}

static void k_ntcopy(char *dst, const char *src, size_t n) {
    for (size_t i = 0; i < n; i += LINE) {
        __m128i a = _mm_load_si128((const __m128i *)(src + i));
        __m128i b = _mm_load_si128((const __m128i *)(src + i + 16));
        __m128i c = _mm_load_si128((const __m128i *)(src + i + 32));
        __m128i d = _mm_load_si128((const __m128i *)(src + i + 48));
        _mm_stream_si128((__m128i *)(dst + i), a);
        _mm_stream_si128((__m128i *)(dst + i + 16), b);
        _mm_stream_si128((__m128i *)(dst + i + 32), c);
        _mm_stream_si128((__m128i *)(dst + i + 48), d);
    }
    _mm_sfence();
}

// K independent chases; each line's first 8 bytes hold the address of the next line on the cycle.
static uint64_t k_chase(char **starts, int k, uint64_t steps) {
    char *p[64];
    for (int j = 0; j < k; j++) p[j] = starts[j];
    for (uint64_t s = 0; s < steps; s++)
        for (int j = 0; j < k; j++) p[j] = *(char **)p[j];
    uint64_t h = 0;
    for (int j = 0; j < k; j++) h ^= (uint64_t)(uintptr_t)p[j];
    return h;
}

// ---------------------------------------------------------------- regions

typedef struct {
    char *stream;   // MIB_PER_THREAD for the streaming kernels
    char *chase;    // MIB_PER_THREAD holding one random cycle over its lines
    char **order;   // the cycle's lines in cycle order (for evenly spaced chase starts)
} region_t;

static size_t region_bytes;
static region_t *regions;

static char *alloc_region(size_t n) {
    void *p = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) die("mmap failed");
    memset(p, 0x5A, n);  // fault every page before any timing
    return (char *)p;
}

static void build_cycle(region_t *r) {
    size_t lines = region_bytes / LINE;
    uint32_t *perm = malloc(lines * sizeof *perm);
    if (!perm) die("malloc failed");
    for (size_t i = 0; i < lines; i++) perm[i] = (uint32_t)i;
    for (size_t i = lines - 1; i > 0; i--) {  // Sattolo: one cycle through every line
        size_t j = (size_t)(rng() % i);
        uint32_t t = perm[i]; perm[i] = perm[j]; perm[j] = t;
    }
    // perm[i] is the successor of line i
    for (size_t i = 0; i < lines; i++)
        *(char **)(r->chase + i * LINE) = r->chase + (size_t)perm[i] * LINE;
    r->order = malloc(lines * sizeof *r->order);
    if (!r->order) die("malloc failed");
    char *q = r->chase;
    for (size_t i = 0; i < lines; i++) { r->order[i] = q; q = *(char **)q; }
    if (q != r->chase) die("chase cycle does not close");
    free(perm);
}

// ---------------------------------------------------------------- cells

enum { K_READ, K_WRITE, K_NTWRITE, K_COPY, K_NTCOPY, K_MEMCPY, K_CHASE };

typedef struct {
    int kind, chains, idx;
    uint64_t passes, steps;
    pthread_barrier_t *bar;
    double t0, t1;
    uint64_t sink;
} job_t;

static void *worker(void *arg) {
    job_t *j = arg;
    region_t *r = &regions[j->idx];
    size_t n = region_bytes, h = region_bytes / 2;
    uint64_t sink = 0;
    pthread_barrier_wait(j->bar);
    j->t0 = now();
    switch (j->kind) {
    case K_READ:  // the barrier keeps every pass: without it GCC calls the pure k_read once
        for (uint64_t i = 0; i < j->passes; i++) {
            sink += k_read(r->stream, n);
            __asm__ volatile("" ::: "memory");
        }
        break;
    case K_WRITE:   for (uint64_t i = 0; i < j->passes; i++) k_write(r->stream, n, i); break;
    case K_NTWRITE: for (uint64_t i = 0; i < j->passes; i++) k_ntwrite(r->stream, n, i); break;
    case K_COPY:    for (uint64_t i = 0; i < j->passes; i++) k_copy(r->stream + h, r->stream, h); break;
    case K_NTCOPY:  for (uint64_t i = 0; i < j->passes; i++) k_ntcopy(r->stream + h, r->stream, h); break;
    case K_MEMCPY:
        for (uint64_t i = 0; i < j->passes; i++) {
            memcpy(r->stream + h, r->stream, h);
            __asm__ volatile("" ::: "memory");
        }
        break;
    case K_CHASE: {
        char *starts[64];
        size_t lines = region_bytes / LINE;
        for (int c = 0; c < j->chains; c++) starts[c] = r->order[(lines / (size_t)j->chains) * (size_t)c];
        sink = k_chase(starts, j->chains, j->steps);
        break;
    }
    }
    j->t1 = now();
    j->sink = sink;
    return NULL;
}

typedef struct { const char *name; int kind, chains; } kernel_t;

static int parse_kernel(const char *s, kernel_t *k) {
    static const struct { const char *n; int kind; } t[] = {
        {"read", K_READ}, {"write", K_WRITE}, {"ntwrite", K_NTWRITE},
        {"copy", K_COPY}, {"ntcopy", K_NTCOPY}, {"memcpy", K_MEMCPY}};
    for (size_t i = 0; i < sizeof t / sizeof *t; i++)
        if (!strcmp(s, t[i].n)) { k->name = t[i].n; k->kind = t[i].kind; k->chains = 0; return 1; }
    if (!strncmp(s, "chase", 5)) {
        int c = atoi(s + 5);
        if (c < 1 || c > 64) return 0;
        k->name = s; k->kind = K_CHASE; k->chains = c;
        return 1;
    }
    return 0;
}

static int split_csv(char *s, char **out, int max) {
    int n = 0;
    for (char *t = strtok(s, ","); t && n < max; t = strtok(NULL, ",")) out[n++] = t;
    return n;
}

static void run_cell(int round, int pos, const kernel_t *k, int threads, double gib, int log2acc) {
    job_t jobs[256];
    pthread_t tid[256];
    pthread_barrier_t bar;
    uint64_t logical_per_pass;
    switch (k->kind) {
    case K_READ: case K_WRITE: case K_NTWRITE: logical_per_pass = region_bytes; break;
    default: logical_per_pass = region_bytes;  // copies: half read + half written
    }
    uint64_t target = (uint64_t)(gib * 1073741824.0);
    uint64_t passes = (target + (uint64_t)threads * logical_per_pass - 1) / ((uint64_t)threads * logical_per_pass);
    if (passes < 1) passes = 1;
    uint64_t accesses = 1ull << log2acc;
    uint64_t steps = k->kind == K_CHASE ? accesses / (uint64_t)k->chains : 0;
    pthread_barrier_init(&bar, NULL, (unsigned)threads);
    for (int i = 0; i < threads; i++) {
        jobs[i] = (job_t){.kind = k->kind, .chains = k->chains, .idx = i, .passes = passes,
                          .steps = steps, .bar = &bar};
        if (pthread_create(&tid[i], NULL, worker, &jobs[i])) die("pthread_create failed");
    }
    double t0 = 1e300, t1 = 0, slow = 0, fast = 1e300;
    uint64_t sink = 0;
    for (int i = 0; i < threads; i++) {
        pthread_join(tid[i], NULL);
        if (jobs[i].t0 < t0) t0 = jobs[i].t0;
        if (jobs[i].t1 > t1) t1 = jobs[i].t1;
        double d = jobs[i].t1 - jobs[i].t0;
        if (d > slow) slow = d;
        if (d < fast) fast = d;
        sink ^= jobs[i].sink;
    }
    pthread_barrier_destroy(&bar);
    uint64_t logical = k->kind == K_CHASE ? (uint64_t)threads * steps * (uint64_t)k->chains * LINE
                                          : (uint64_t)threads * passes * logical_per_pass;
    printf("{\"round\":%d,\"pos\":%d,\"kernel\":\"%s\",\"threads\":%d,\"chains\":%d,"
           "\"passes\":%llu,\"accesses_per_thread\":%llu,\"logical_bytes\":%llu,\"seconds\":%.9f,"
           "\"thread_slowest\":%.9f,\"thread_fastest\":%.9f,\"sink\":%llu}\n",
           round, pos, k->name, threads, k->chains, (unsigned long long)passes,
           (unsigned long long)(k->kind == K_CHASE ? steps * (uint64_t)k->chains : 0),
           (unsigned long long)logical, t1 - t0, slow, fast, (unsigned long long)(sink & 1));
    fflush(stdout);
}

// ---------------------------------------------------------------- self-test

static int selftest(void) {
    region_bytes = 1 << 20;
    rng_state = 1;
    region_t r = {alloc_region(region_bytes), alloc_region(region_bytes), NULL};
    regions = &r;
    size_t h = region_bytes / 2;
    k_write(r.stream, region_bytes, 0x0101010101010101ull);
    for (size_t i = 0; i < region_bytes; i++) if ((unsigned char)r.stream[i] != 1) return printf("FAIL write\n"), 1;
    k_ntwrite(r.stream, region_bytes, 0x0202020202020202ull);
    for (size_t i = 0; i < region_bytes; i++) if ((unsigned char)r.stream[i] != 2) return printf("FAIL ntwrite\n"), 1;
    for (size_t i = 0; i < h; i++) r.stream[i] = (char)(i * 7 + 3);
    k_copy(r.stream + h, r.stream, h);
    if (memcmp(r.stream + h, r.stream, h)) return printf("FAIL copy\n"), 1;
    memset(r.stream + h, 0, h);
    k_ntcopy(r.stream + h, r.stream, h);
    if (memcmp(r.stream + h, r.stream, h)) return printf("FAIL ntcopy\n"), 1;
    // read: XOR of all 64-bit words equals the kernel's fold
    uint64_t want = 0, w;
    for (size_t i = 0; i < region_bytes; i += 8) { memcpy(&w, r.stream + i, 8); want ^= w; }
    if (k_read(r.stream, region_bytes) != want) return printf("FAIL read\n"), 1;
    build_cycle(&r);  // dies if the cycle does not cover every line
    size_t lines = region_bytes / LINE;
    char *s1[1] = {r.chase};
    if ((char *)(uintptr_t)k_chase(s1, 1, lines) != r.chase) return printf("FAIL chase period\n"), 1;
    char *s2[1] = {r.chase};
    if ((char *)(uintptr_t)k_chase(s2, 1, 5) != r.order[5]) return printf("FAIL chase order\n"), 1;
    printf("SELFTEST PASS\n");
    return 0;
}

int main(int argc, char **argv) {
    if (argc >= 2 && !strcmp(argv[1], "SELFTEST")) return selftest();
    if (argc != 9 || strcmp(argv[1], "RUN"))
        die("usage: bw SELFTEST | bw RUN mib_per_thread stream_gib log2_accesses rounds seed threads,.. kernels,..");
    size_t mib = (size_t)atol(argv[2]);
    double gib = atof(argv[3]);
    int log2acc = atoi(argv[4]), rounds = atoi(argv[5]);
    rng_state = (uint64_t)strtoull(argv[6], NULL, 10);
    char *ts[64], *ks[64];
    int nt = split_csv(argv[7], ts, 64), nk = split_csv(argv[8], ks, 64);
    int threads[64], tmax = 0;
    kernel_t kern[64];
    for (int i = 0; i < nt; i++) {
        threads[i] = atoi(ts[i]);
        if (threads[i] < 1 || threads[i] > 256) die("bad thread count");
        if (threads[i] > tmax) tmax = threads[i];
    }
    for (int i = 0; i < nk; i++) if (!parse_kernel(ks[i], &kern[i])) die("bad kernel");
    if (mib < 1 || gib <= 0 || log2acc < 10 || log2acc > 34 || rounds < 1) die("bad sizes");
    region_bytes = mib << 20;
    regions = calloc((size_t)tmax, sizeof *regions);
    if (!regions) die("calloc failed");
    double a0 = now();
    for (int i = 0; i < tmax; i++) {
        regions[i].stream = alloc_region(region_bytes);
        regions[i].chase = alloc_region(region_bytes);
        build_cycle(&regions[i]);
    }
    fprintf(stderr, "bw: %d regions of 2 x %zu MiB ready in %.2f s\n", tmax, mib, now() - a0);
    int cells = nt * nk;
    int *ord = malloc((size_t)cells * sizeof *ord);
    if (!ord) die("malloc failed");
    for (int r = 0; r < rounds; r++) {
        for (int c = 0; c < cells; c++) ord[c] = c;
        for (int c = cells - 1; c > 0; c--) {  // a fresh seeded order every round
            int j = (int)(rng() % (uint64_t)(c + 1));
            int t = ord[c]; ord[c] = ord[j]; ord[j] = t;
        }
        for (int c = 0; c < cells; c++)
            run_cell(r, c, &kern[ord[c] % nk], threads[ord[c] / nk], gib, log2acc);
    }
    return 0;
}
