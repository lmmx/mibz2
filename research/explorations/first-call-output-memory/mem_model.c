// Standalone memory-physics and overlap microbenchmark for first-call output memory.
// Research diagnostic only (research/explorations/first-call-output-memory).
// Build: cc -std=c11 -O2 -Wall -Wextra -mavx2 -pthread mem_model.c -o mem_model
//
// Usage:
//   mem_model --selftest
//   mem_model <arm> <threads>

#define _GNU_SOURCE
#include <errno.h>
#include <immintrin.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <time.h>

#ifndef MADV_POPULATE_WRITE
#define MADV_POPULATE_WRITE 23
#endif

#define PAGE_SIZE_B 4096UL
#define DEFAULT_TOTAL_BYTES 838803456UL  // 838,800,784 rounded up to 4 KiB pages (204,786 pages)
#define CHUNK_880K (880UL * 1024UL)
#define CHUNK_512K (512UL * 1024UL)
#define CHUNK_128K (128UL * 1024UL)
#define CHUNK_64K  (64UL * 1024UL)
#define CHUNK_4M   (4UL * 1024UL * 1024UL)
#define STRIDE_2M  (2UL * 1024UL * 1024UL)

#define OVERLAP_BLOCKS 932UL
#define CHASE_BYTES    (1UL << 20)  // 1 MiB chase region per thread (stays in VM 2 MiB L2, ~misses L1d)
#define CHASE_LINES    (CHASE_BYTES / 64UL)
#define CHASE_STEPS    36000UL      // tuned to ~250 ms total wall at 4T (~1.08 ms/block * 932 / 4)

static uint64_t g_total_bytes = DEFAULT_TOTAL_BYTES;
static uint64_t g_overlap_blocks = OVERLAP_BLOCKS;
static uint64_t g_chase_steps = CHASE_STEPS;

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1e3 + (double)ts.tv_nsec * 1e-6;
}

typedef struct {
    double user_ms;
    double sys_ms;
    long minflt;
    long majflt;
    long maxrss_kb;
} usage_t;

static usage_t get_usage(void) {
    struct rusage ru;
    if (getrusage(RUSAGE_SELF, &ru) != 0) {
        perror("getrusage");
        exit(2);
    }
    usage_t u;
    u.user_ms = (double)ru.ru_utime.tv_sec * 1e3 + (double)ru.ru_utime.tv_usec * 1e-3;
    u.sys_ms = (double)ru.ru_stime.tv_sec * 1e3 + (double)ru.ru_stime.tv_usec * 1e-3;
    u.minflt = ru.ru_minflt;
    u.majflt = ru.ru_majflt;
    u.maxrss_kb = ru.ru_maxrss;
    return u;
}

static uint64_t splitmix64(uint64_t *state) {
    uint64_t z = (*state += 0x9E3779B97F4A7C15ULL);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
    return z ^ (z >> 31);
}

static inline void mpw_range(char *p, size_t len, _Atomic uint64_t *calls, _Atomic uint64_t *bytes, _Atomic uint64_t *fails) {
    uintptr_t start = (uintptr_t)p;
    uintptr_t lo = (start + PAGE_SIZE_B - 1) & ~(PAGE_SIZE_B - 1);
    uintptr_t hi = (start + len) & ~(PAGE_SIZE_B - 1);
    if (hi > lo) {
        int r = madvise((void *)lo, (size_t)(hi - lo), MADV_POPULATE_WRITE);
        atomic_fetch_add_explicit(calls, 1, memory_order_relaxed);
        if (r == 0) {
            atomic_fetch_add_explicit(bytes, (uint64_t)(hi - lo), memory_order_relaxed);
        } else {
            atomic_fetch_add_explicit(fails, 1, memory_order_relaxed);
        }
    }
}

static inline void store_avx2(char *p, size_t n, uint8_t pat) {
    __m256i v = _mm256_set1_epi8((char)pat);
    size_t i = 0;
    for (; i + 128 <= n; i += 128) {
        _mm256_store_si256((__m256i *)(p + i), v);
        _mm256_store_si256((__m256i *)(p + i + 32), v);
        _mm256_store_si256((__m256i *)(p + i + 64), v);
        _mm256_store_si256((__m256i *)(p + i + 96), v);
    }
    for (; i + 32 <= n; i += 32) {
        _mm256_store_si256((__m256i *)(p + i), v);
    }
    for (; i < n; i++) {
        p[i] = (char)pat;
    }
}

static inline void store_nt_avx2(char *p, size_t n, uint8_t pat) {
    __m256i v = _mm256_set1_epi8((char)pat);
    size_t i = 0;
    for (; i + 128 <= n; i += 128) {
        _mm256_stream_si256((__m256i *)(p + i), v);
        _mm256_stream_si256((__m256i *)(p + i + 32), v);
        _mm256_stream_si256((__m256i *)(p + i + 64), v);
        _mm256_stream_si256((__m256i *)(p + i + 96), v);
    }
    for (; i + 32 <= n; i += 32) {
        _mm256_stream_si256((__m256i *)(p + i), v);
    }
    for (; i < n; i++) {
        p[i] = (char)pat;
    }
}

static inline uint64_t xor_fold_avx2(const char *p, size_t n) {
    __m256i a = _mm256_setzero_si256();
    __m256i b = a;
    size_t i = 0;
    for (; i + 64 <= n; i += 64) {
        a = _mm256_xor_si256(a, _mm256_load_si256((const __m256i *)(p + i)));
        b = _mm256_xor_si256(b, _mm256_load_si256((const __m256i *)(p + i + 32)));
    }
    for (; i + 32 <= n; i += 32) {
        a = _mm256_xor_si256(a, _mm256_load_si256((const __m256i *)(p + i)));
    }
    a = _mm256_xor_si256(a, b);
    uint64_t tmp[4];
    _mm256_storeu_si256((__m256i *)tmp, a);
    uint64_t h = tmp[0] ^ tmp[1] ^ tmp[2] ^ tmp[3];
    for (; i < n; i++) {
        h ^= (uint64_t)(uint8_t)p[i];
    }
    return h;
}

static inline void store_and_fold_tiled(char *p, size_t n, size_t tile, uint8_t pat, uint64_t *acc) {
    for (size_t off = 0; off < n; off += tile) {
        size_t len = (n - off < tile) ? (n - off) : tile;
        store_avx2(p + off, len, pat);
        *acc ^= xor_fold_avx2(p + off, len);
    }
}

static inline void touch_1b(char *p, size_t n, uint8_t pat) {
    volatile char *vp = (volatile char *)p;
    for (size_t i = 0; i < n; i += PAGE_SIZE_B) {
        vp[i] = (char)pat;
    }
}

static char *alloc_fresh(size_t n) {
    void *p = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) {
        perror("mmap");
        exit(2);
    }
    return (char *)p;
}

static uint32_t *build_chase_cycle(uint64_t seed) {
    uint32_t *next = aligned_alloc(64, CHASE_BYTES);
    if (!next) {
        perror("aligned_alloc");
        exit(2);
    }
    uint32_t *perm = malloc(CHASE_LINES * sizeof(uint32_t));
    if (!perm) {
        perror("malloc");
        exit(2);
    }
    for (size_t i = 0; i < CHASE_LINES; i++) perm[i] = (uint32_t)i;
    uint64_t st = seed;
    for (size_t i = CHASE_LINES - 1; i > 0; i--) {
        size_t j = (size_t)(splitmix64(&st) % i);
        uint32_t tmp = perm[i];
        perm[i] = perm[j];
        perm[j] = tmp;
    }
    for (size_t i = 0; i < CHASE_LINES; i++) {
        next[i * 16] = perm[i];
    }
    free(perm);
    return next;
}

static uint64_t run_compute(const uint32_t *next, uint32_t start_line, uint64_t steps) {
    uint32_t p0 = start_line;
    uint32_t p1 = (uint32_t)((start_line + CHASE_LINES / 2) % CHASE_LINES);
    uint64_t mix = (uint64_t)start_line * 0x9E3779B97F4A7C15ULL;
    for (uint64_t s = 0; s < steps; s++) {
        p0 = next[(size_t)p0 * 16];
        p1 = next[(size_t)p1 * 16];
        mix = (mix ^ p0) * 0xBF58476D1CE4E5B9ULL;
        mix = (mix ^ p1) + 0x94D049BB133111EBULL;
    }
    return mix ^ p0 ^ p1;
}

enum arm_id {
    ARM_PREFAULT_WRITE,
    ARM_PREFAULT_NTWRITE,
    ARM_FRESH_TOUCH_1B,
    ARM_FRESH_WRITE,
    ARM_FRESH_WRITE_CRC32K,
    ARM_FRESH_WRITE_CRC8K,
    ARM_FRESH_NTWRITE,
    ARM_FRESH_MPW_ONLY_880K,
    ARM_FRESH_MPW_WRITE_880K,
    ARM_FRESH_MPW_WRITE_128K,
    ARM_FRESH_MPW_WRITE_64K,
    ARM_FRESH_MPW_WRITE_4M,
    ARM_FRESH_MPW_NTWRITE_880K,
    ARM_FRESH_ALL_MPW_THEN_WRITE,
    ARM_FRESH_ALL_MPW_THEN_NTWRITE,
    ARM_PTL_ADJACENT,
    ARM_PTL_STRIDED,
    ARM_REUSE_PASS2_WRITE,
    ARM_REUSE_PASS2_NTWRITE,
    ARM_OVERLAP_COMPUTE_ONLY,
    ARM_OVERLAP_FRESH_WRITE_ONLY,
    ARM_OVERLAP_INTERLEAVED,
};

typedef struct {
    const char *name;
    enum arm_id id;
    int need_prefault;
    int is_reuse;
    int is_two_phase_all_mpw;
    int is_ptl;
    int is_overlap;
    int is_nt;
    size_t chunk_bytes;
} arm_spec_t;

static const arm_spec_t ARMS[] = {
    {"prefault_write",             ARM_PREFAULT_WRITE,             1, 0, 0, 0, 0, 0, CHUNK_880K},
    {"prefault_ntwrite",           ARM_PREFAULT_NTWRITE,           1, 0, 0, 0, 0, 1, CHUNK_880K},
    {"fresh_touch_1b",             ARM_FRESH_TOUCH_1B,             0, 0, 0, 0, 0, 0, CHUNK_880K},
    {"fresh_write",                ARM_FRESH_WRITE,                0, 0, 0, 0, 0, 0, CHUNK_880K},
    {"fresh_write_crc32k",         ARM_FRESH_WRITE_CRC32K,         0, 0, 0, 0, 0, 0, CHUNK_880K},
    {"fresh_write_crc8k",          ARM_FRESH_WRITE_CRC8K,          0, 0, 0, 0, 0, 0, CHUNK_880K},
    {"fresh_ntwrite",              ARM_FRESH_NTWRITE,              0, 0, 0, 0, 0, 1, CHUNK_880K},
    {"fresh_mpw_only_880k",        ARM_FRESH_MPW_ONLY_880K,        0, 0, 0, 0, 0, 0, CHUNK_880K},
    {"fresh_mpw_write_880k",       ARM_FRESH_MPW_WRITE_880K,       0, 0, 0, 0, 0, 0, CHUNK_880K},
    {"fresh_mpw_write_128k",       ARM_FRESH_MPW_WRITE_128K,       0, 0, 0, 0, 0, 0, CHUNK_128K},
    {"fresh_mpw_write_64k",        ARM_FRESH_MPW_WRITE_64K,        0, 0, 0, 0, 0, 0, CHUNK_64K},
    {"fresh_mpw_write_4m",         ARM_FRESH_MPW_WRITE_4M,         0, 0, 0, 0, 0, 0, CHUNK_4M},
    {"fresh_mpw_ntwrite_880k",     ARM_FRESH_MPW_NTWRITE_880K,     0, 0, 0, 0, 0, 1, CHUNK_880K},
    {"fresh_all_mpw_then_write",   ARM_FRESH_ALL_MPW_THEN_WRITE,   0, 0, 1, 0, 0, 0, CHUNK_880K},
    {"fresh_all_mpw_then_ntwrite", ARM_FRESH_ALL_MPW_THEN_NTWRITE, 0, 0, 1, 0, 0, 1, CHUNK_880K},
    {"ptl_adjacent",               ARM_PTL_ADJACENT,               0, 0, 0, 1, 0, 0, CHUNK_512K},
    {"ptl_strided",                ARM_PTL_STRIDED,                0, 0, 0, 1, 0, 0, CHUNK_512K},
    {"reuse_pass2_write",          ARM_REUSE_PASS2_WRITE,          0, 1, 0, 0, 0, 0, CHUNK_880K},
    {"reuse_pass2_ntwrite",        ARM_REUSE_PASS2_NTWRITE,        0, 1, 0, 0, 0, 1, CHUNK_880K},
    {"overlap_compute_only",       ARM_OVERLAP_COMPUTE_ONLY,       0, 0, 0, 0, 1, 0, CHUNK_880K},
    {"overlap_fresh_write_only",   ARM_OVERLAP_FRESH_WRITE_ONLY,   0, 0, 0, 0, 1, 0, CHUNK_880K},
    {"overlap_interleaved",        ARM_OVERLAP_INTERLEAVED,        0, 0, 0, 0, 1, 0, CHUNK_880K},
};

static const size_t NUM_ARMS = sizeof(ARMS) / sizeof(ARMS[0]);

static const arm_spec_t *find_arm(const char *name) {
    for (size_t i = 0; i < NUM_ARMS; i++) {
        if (strcmp(ARMS[i].name, name) == 0) return &ARMS[i];
    }
    return NULL;
}

typedef struct {
    const arm_spec_t *spec;
    int tid;
    int threads;
    char *buf;
    size_t total_bytes;
    int phase;  // 0 = single/first, 1 = store phase after all_mpw, 2 = mpw phase of all_mpw
    uint8_t pat;
    _Atomic size_t *next_chunk;
    size_t num_chunks;
    _Atomic uint64_t *mpw_calls;
    _Atomic uint64_t *mpw_bytes;
    _Atomic uint64_t *mpw_fails;
    pthread_barrier_t *bar;
    uint32_t *chase;
    uint64_t checksum;
} worker_arg_t;

static void exec_chunk(const worker_arg_t *w, size_t off, size_t len, uint64_t *acc) {
    char *p = w->buf + off;
    switch (w->spec->id) {
    case ARM_PREFAULT_WRITE:
    case ARM_FRESH_WRITE:
    case ARM_REUSE_PASS2_WRITE:
    case ARM_PTL_ADJACENT:
    case ARM_PTL_STRIDED:
        store_avx2(p, len, w->pat);
        break;
    case ARM_PREFAULT_NTWRITE:
    case ARM_FRESH_NTWRITE:
    case ARM_REUSE_PASS2_NTWRITE:
        store_nt_avx2(p, len, w->pat);
        break;
    case ARM_FRESH_TOUCH_1B:
        touch_1b(p, len, w->pat);
        break;
    case ARM_FRESH_WRITE_CRC32K:
        store_and_fold_tiled(p, len, 32UL * 1024UL, w->pat, acc);
        break;
    case ARM_FRESH_WRITE_CRC8K:
        store_and_fold_tiled(p, len, 8UL * 1024UL, w->pat, acc);
        break;
    case ARM_FRESH_MPW_ONLY_880K:
        mpw_range(p, len, w->mpw_calls, w->mpw_bytes, w->mpw_fails);
        break;
    case ARM_FRESH_MPW_WRITE_880K:
    case ARM_FRESH_MPW_WRITE_128K:
    case ARM_FRESH_MPW_WRITE_64K:
    case ARM_FRESH_MPW_WRITE_4M:
        mpw_range(p, len, w->mpw_calls, w->mpw_bytes, w->mpw_fails);
        store_avx2(p, len, w->pat);
        break;
    case ARM_FRESH_MPW_NTWRITE_880K:
        mpw_range(p, len, w->mpw_calls, w->mpw_bytes, w->mpw_fails);
        store_nt_avx2(p, len, w->pat);
        break;
    case ARM_FRESH_ALL_MPW_THEN_WRITE:
        if (w->phase == 2) {
            mpw_range(p, len, w->mpw_calls, w->mpw_bytes, w->mpw_fails);
        } else {
            store_avx2(p, len, w->pat);
        }
        break;
    case ARM_FRESH_ALL_MPW_THEN_NTWRITE:
        if (w->phase == 2) {
            mpw_range(p, len, w->mpw_calls, w->mpw_bytes, w->mpw_fails);
        } else {
            store_nt_avx2(p, len, w->pat);
        }
        break;
    case ARM_OVERLAP_COMPUTE_ONLY:
    case ARM_OVERLAP_FRESH_WRITE_ONLY:
    case ARM_OVERLAP_INTERLEAVED:
        break;
    }
}

static size_t ptl_chunk_offset(size_t idx, size_t num_chunks, size_t chunk_bytes, int strided) {
    if (!strided) {
        return idx * chunk_bytes;
    }
    // 4 sub-blocks per 2 MiB PMD (when chunk_bytes == 512 KiB).
    // Walk all PMD slot 0s first, then slot 1s, slot 2s, slot 3s so concurrent workers touch disjoint 2 MiB PMDs.
    size_t per_pmd = STRIDE_2M / chunk_bytes;
    if (per_pmd < 2) return idx * chunk_bytes;
    size_t num_pmds = (num_chunks + per_pmd - 1) / per_pmd;
    size_t s = 0, cur = 0;
    for (size_t slot = 0; slot < per_pmd; slot++) {
        size_t count = 0;
        for (size_t p = 0; p < num_pmds; p++) {
            size_t real = p * per_pmd + slot;
            if (real < num_chunks) count++;
        }
        if (idx < cur + count) {
            size_t p = idx - cur;
            s = p * per_pmd + slot;
            break;
        }
        cur += count;
    }
    return s * chunk_bytes;
}

static void *worker_fn(void *arg) {
    worker_arg_t *w = (worker_arg_t *)arg;
    uint64_t acc = 0;
    pthread_barrier_wait(w->bar);

    if (w->spec->is_overlap) {
        size_t bsz = w->total_bytes / g_overlap_blocks;
        // Round down to 4 KiB page boundary so blocks don't share pages unless the last remainder block.
        bsz = (bsz / PAGE_SIZE_B) * PAGE_SIZE_B;
        if (bsz == 0) bsz = PAGE_SIZE_B;
        for (;;) {
            size_t b = atomic_fetch_add_explicit(w->next_chunk, 1, memory_order_relaxed);
            if (b >= g_overlap_blocks) break;
            size_t off = b * bsz;
            size_t len = (b + 1 == g_overlap_blocks) ? (w->total_bytes - off) : bsz;
            if (w->spec->id == ARM_OVERLAP_COMPUTE_ONLY || w->spec->id == ARM_OVERLAP_INTERLEAVED) {
                uint32_t start = (uint32_t)((b * 977UL) % CHASE_LINES);
                acc ^= run_compute(w->chase, start, g_chase_steps);
            }
            if (w->spec->id == ARM_OVERLAP_FRESH_WRITE_ONLY || w->spec->id == ARM_OVERLAP_INTERLEAVED) {
                if (off < w->total_bytes) {
                    store_avx2(w->buf + off, len, w->pat);
                }
            }
        }
    } else if (w->spec->is_ptl) {
        int strided = (w->spec->id == ARM_PTL_STRIDED);
        for (;;) {
            size_t idx = atomic_fetch_add_explicit(w->next_chunk, 1, memory_order_relaxed);
            if (idx >= w->num_chunks) break;
            size_t off = ptl_chunk_offset(idx, w->num_chunks, w->spec->chunk_bytes, strided);
            size_t len = (w->total_bytes - off < w->spec->chunk_bytes) ? (w->total_bytes - off) : w->spec->chunk_bytes;
            exec_chunk(w, off, len, &acc);
        }
    } else {
        // Static contiguous slice per thread, traversed in chunk_bytes units.
        // Round slice boundary up to 4 KiB page boundary so threads don't false-share a page.
        size_t per_t = ((w->total_bytes + (size_t)w->threads - 1) / (size_t)w->threads);
        per_t = ((per_t + PAGE_SIZE_B - 1) / PAGE_SIZE_B) * PAGE_SIZE_B;
        size_t start = (size_t)w->tid * per_t;
        size_t stop = start + per_t;
        if (start > w->total_bytes) start = w->total_bytes;
        if (stop > w->total_bytes) stop = w->total_bytes;
        size_t chunk = w->spec->chunk_bytes;
        for (size_t off = start; off < stop; off += chunk) {
            size_t len = (stop - off < chunk) ? (stop - off) : chunk;
            exec_chunk(w, off, len, &acc);
        }
    }

    if (w->spec->is_nt && w->phase != 2) {
        _mm_sfence();
    }
    w->checksum = acc;
    return NULL;
}

typedef struct {
    double call_ms;
    double prov_ms;
    double store_ms;
    double drop_ms;
    usage_t u;
    uint64_t mpw_calls;
    uint64_t mpw_bytes;
    uint64_t mpw_fails;
    uint64_t checksum;
} run_result_t;

static run_result_t run_phase(
    const arm_spec_t *spec,
    int threads,
    char *buf,
    size_t total_bytes,
    int phase,
    uint8_t pat,
    uint32_t *chase_tables[]
) {
    worker_arg_t args[64];
    pthread_t tids[64];
    pthread_barrier_t bar;
    _Atomic size_t next_chunk = 0;
    _Atomic uint64_t mpw_calls = 0, mpw_bytes = 0, mpw_fails = 0;
    size_t num_chunks = (total_bytes + spec->chunk_bytes - 1) / spec->chunk_bytes;

    pthread_barrier_init(&bar, NULL, (unsigned)threads);
    usage_t u0 = get_usage();
    double t0 = now_ms();

    for (int i = 0; i < threads; i++) {
        args[i] = (worker_arg_t){
            .spec = spec,
            .tid = i,
            .threads = threads,
            .buf = buf,
            .total_bytes = total_bytes,
            .phase = phase,
            .pat = pat,
            .next_chunk = &next_chunk,
            .num_chunks = num_chunks,
            .mpw_calls = &mpw_calls,
            .mpw_bytes = &mpw_bytes,
            .mpw_fails = &mpw_fails,
            .bar = &bar,
            .chase = chase_tables ? chase_tables[i] : NULL,
            .checksum = 0,
        };
    }
    for (int i = 1; i < threads; i++) {
        if (pthread_create(&tids[i], NULL, worker_fn, &args[i]) != 0) {
            perror("pthread_create");
            exit(2);
        }
    }
    worker_fn(&args[0]);
    for (int i = 1; i < threads; i++) {
        pthread_join(tids[i], NULL);
    }

    double t1 = now_ms();
    usage_t u1 = get_usage();
    pthread_barrier_destroy(&bar);

    uint64_t h = 0;
    for (int i = 0; i < threads; i++) h ^= args[i].checksum;

    run_result_t r = {0};
    r.call_ms = t1 - t0;
    r.u.user_ms = u1.user_ms - u0.user_ms;
    r.u.sys_ms = u1.sys_ms - u0.sys_ms;
    r.u.minflt = u1.minflt - u0.minflt;
    r.u.majflt = u1.majflt - u0.majflt;
    r.u.maxrss_kb = u1.maxrss_kb;
    r.mpw_calls = atomic_load(&mpw_calls);
    r.mpw_bytes = atomic_load(&mpw_bytes);
    r.mpw_fails = atomic_load(&mpw_fails);
    r.checksum = h;
    return r;
}

static uint64_t check_buffer_pattern(const char *buf, size_t n, uint8_t pat, int every_page_only) {
    uint64_t bad = 0;
    if (every_page_only) {
        for (size_t i = 0; i < n; i += PAGE_SIZE_B) {
            if ((uint8_t)buf[i] != pat) bad++;
        }
    } else {
        for (size_t i = 0; i < n; i++) {
            if ((uint8_t)buf[i] != pat) bad++;
        }
    }
    return bad;
}

static int selftest(void) {
    size_t n = 16UL * 1024UL * 1024UL;  // 16 MiB
    g_overlap_blocks = 16;
    g_chase_steps = 64;
    uint32_t *chases[4];
    for (int i = 0; i < 4; i++) chases[i] = build_chase_cycle(1000 + (uint64_t)i);

    for (size_t i = 0; i < NUM_ARMS; i++) {
        const arm_spec_t *s = &ARMS[i];
        int threads = (s->is_ptl || s->is_overlap) ? 4 : 4;
        char *buf = alloc_fresh(n);
        uint8_t pat = 0xA5;
        if (s->need_prefault) {
            memset(buf, 0x5A, n);
        }
        if (s->is_reuse) {
            run_phase(s, threads, buf, n, 0, 0x33, chases);
        }
        run_result_t r;
        if (s->is_two_phase_all_mpw) {
            run_result_t p = run_phase(s, threads, buf, n, 2, pat, chases);
            run_result_t st = run_phase(s, threads, buf, n, 1, pat, chases);
            r = st;
            r.mpw_calls = p.mpw_calls;
            r.mpw_bytes = p.mpw_bytes;
            r.mpw_fails = p.mpw_fails;
        } else {
            r = run_phase(s, threads, buf, n, 0, pat, chases);
        }
        uint64_t bad = 0;
        if (s->id == ARM_FRESH_TOUCH_1B) {
            bad = check_buffer_pattern(buf, n, pat, 1);
        } else if (s->id == ARM_FRESH_MPW_ONLY_880K) {
            bad = check_buffer_pattern(buf, n, 0x00, 0);
        } else if (s->id == ARM_OVERLAP_COMPUTE_ONLY) {
            if (r.checksum == 0) bad = 1;
        } else if (s->id == ARM_OVERLAP_FRESH_WRITE_ONLY || s->id == ARM_OVERLAP_INTERLEAVED) {
            size_t bsz = (n / g_overlap_blocks / PAGE_SIZE_B) * PAGE_SIZE_B;
            size_t covered = bsz * g_overlap_blocks;
            if (covered > n) covered = n;
            bad = check_buffer_pattern(buf, n, pat, 0);
        } else {
            bad = check_buffer_pattern(buf, n, pat, 0);
        }
        if (bad != 0) {
            fprintf(stderr, "SELFTEST FAIL: arm=%s bad=%llu\n", s->name, (unsigned long long)bad);
            return 1;
        }
        if (s->id == ARM_FRESH_WRITE_CRC32K || s->id == ARM_FRESH_WRITE_CRC8K) {
            // XOR of identical 0xA5 bytes over even length is 0; test non-zero check via known byte check
        }
        munmap(buf, n);
    }

    // Verify ptl_strided covers every chunk exactly once.
    size_t nc = 13;
    int seen[13] = {0};
    for (size_t idx = 0; idx < nc; idx++) {
        size_t off = ptl_chunk_offset(idx, nc, CHUNK_512K, 1);
        size_t k = off / CHUNK_512K;
        if (k >= nc || seen[k]) {
            fprintf(stderr, "SELFTEST FAIL: ptl_strided permutation invalid at idx=%zu k=%zu\n", idx, k);
            return 1;
        }
        seen[k] = 1;
    }

    // Verify xor_fold_avx2 matches scalar XOR.
    char *tmp = aligned_alloc(64, 4096);
    uint64_t st = 42;
    for (size_t i = 0; i < 4096; i++) tmp[i] = (char)(splitmix64(&st) & 0xFF);
    uint64_t got = xor_fold_avx2(tmp, 4096);
    uint64_t want = 0;
    for (size_t j = 0; j < 4; j++) {
        uint64_t lane = 0;
        for (size_t i = j * 8; i < 4096; i += 32) {
            uint64_t v = 0;
            memcpy(&v, tmp + i, 8);
            lane ^= v;
        }
        want ^= lane;
    }
    free(tmp);
    if (got != want) {
        fprintf(stderr, "SELFTEST FAIL: xor_fold_avx2 mismatch %llx vs %llx\n",
                (unsigned long long)got, (unsigned long long)want);
        return 1;
    }

    for (int i = 0; i < 4; i++) free(chases[i]);
    printf("SELFTEST PASS (%zu arms)\n", NUM_ARMS);
    return 0;
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--selftest") == 0) {
        return selftest();
    }
    if (argc != 3) {
        fprintf(stderr, "usage: %s --selftest | <arm> <threads>\n", argv[0]);
        return 2;
    }
    const arm_spec_t *spec = find_arm(argv[1]);
    if (!spec) {
        fprintf(stderr, "unknown arm: %s\n", argv[1]);
        return 2;
    }
    int threads = atoi(argv[2]);
    if (threads < 1 || threads > 64) {
        fprintf(stderr, "bad threads: %d\n", threads);
        return 2;
    }

    size_t n = g_total_bytes;
    uint32_t *chases[64] = {0};
    if (spec->is_overlap) {
        for (int i = 0; i < threads; i++) chases[i] = build_chase_cycle(0xC0FFEEULL + (uint64_t)i);
    }

    char *buf = alloc_fresh(n);
    if (spec->need_prefault) {
        memset(buf, 0x5A, n);
    }

    double pass1_ms = 0.0;
    if (spec->is_reuse) {
        // Warm pass outside timed region.
        run_result_t warm = run_phase(spec, threads, buf, n, 0, 0x33, chases);
        pass1_ms = warm.call_ms;
    }

    run_result_t r = {0};
    if (spec->is_two_phase_all_mpw) {
        run_result_t rp = run_phase(spec, threads, buf, n, 2, 0xA5, chases);
        run_result_t rs = run_phase(spec, threads, buf, n, 1, 0xA5, chases);
        r.call_ms = rp.call_ms + rs.call_ms;
        r.prov_ms = rp.call_ms;
        r.store_ms = rs.call_ms;
        r.u.user_ms = rp.u.user_ms + rs.u.user_ms;
        r.u.sys_ms = rp.u.sys_ms + rs.u.sys_ms;
        r.u.minflt = rp.u.minflt + rs.u.minflt;
        r.u.majflt = rp.u.majflt + rs.u.majflt;
        r.u.maxrss_kb = rs.u.maxrss_kb;
        r.mpw_calls = rp.mpw_calls;
        r.mpw_bytes = rp.mpw_bytes;
        r.mpw_fails = rp.mpw_fails;
        r.checksum = rs.checksum;
    } else {
        r = run_phase(spec, threads, buf, n, 0, 0xA5, chases);
    }

    double td0 = now_ms();
    munmap(buf, n);
    double td1 = now_ms();
    r.drop_ms = td1 - td0;

    if (spec->is_overlap) {
        for (int i = 0; i < threads; i++) free(chases[i]);
    }

    double gbs = ((double)n / 1e9) / (r.call_ms / 1e3);
    printf("{\"arm\":\"%s\",\"threads\":%d,\"bytes\":%zu,\"call_ms\":%.3f,\"prov_ms\":%.3f,\"store_ms\":%.3f,\"drop_ms\":%.3f,\"pass1_ms\":%.3f,\"gb_s\":%.3f,\"user_ms\":%.2f,\"sys_ms\":%.2f,\"minflt\":%ld,\"majflt\":%ld,\"rss_kb\":%ld,\"mpw_calls\":%llu,\"mpw_bytes\":%llu,\"mpw_fails\":%llu,\"checksum\":\"%016llx\"}\n",
           spec->name, threads, n, r.call_ms, r.prov_ms, r.store_ms, r.drop_ms, pass1_ms, gbs,
           r.u.user_ms, r.u.sys_ms, r.u.minflt, r.u.majflt, r.u.maxrss_kb,
           (unsigned long long)r.mpw_calls, (unsigned long long)r.mpw_bytes,
           (unsigned long long)r.mpw_fails, (unsigned long long)r.checksum);
    return 0;
}
