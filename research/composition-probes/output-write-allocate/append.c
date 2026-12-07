/* Exploratory model of decode_parallel's serial assembly (src/lib.rs decode_parallel:
 * out.extend_from_slice(&b) for each ready block): blocks of BLK bytes, from one hot
 * recycled source buffer, appended into one fresh destination of TOTAL bytes.
 * Arms: memcpy (glibc, as extend_from_slice), nt (64-byte non-temporal stores + sfence),
 * each again into a destination prefaulted before timing (isolates page-fault zeroing),
 * and each into a destination advised MADV_HUGEPAGE (faults in 2 MiB pages, not timed apart).
 * Output: one TSV row per (round, arm): arm, round, ms, GB/s, checksum. VM timings are
 * exploratory, never evidence for a production verdict. */
#define _GNU_SOURCE
#include <immintrin.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }

static void nt_copy(uint8_t *dst, const uint8_t *src, size_t n) {
    size_t head = (64 - ((uintptr_t)dst & 63)) & 63;
    if (head > n) head = n;
    memcpy(dst, src, head);
    size_t i = head;
    for (; i + 64 <= n; i += 64) {
        __m256i a = _mm256_loadu_si256((const __m256i *)(src + i));
        __m256i b = _mm256_loadu_si256((const __m256i *)(src + i + 32));
        _mm256_stream_si256((__m256i *)(dst + i), a);
        _mm256_stream_si256((__m256i *)(dst + i + 32), b);
    }
    memcpy(dst + i, src + i, n - i);
}

int main(int argc, char **argv) {
    size_t total = argc > 1 ? strtoull(argv[1], 0, 10) : 838800000ull;
    size_t blk = argc > 2 ? strtoull(argv[2], 0, 10) : 900000ull;
    int rounds = argc > 3 ? atoi(argv[3]) : 7;
    uint8_t *src = aligned_alloc(64, (blk + 63) / 64 * 64);
    for (size_t i = 0; i < blk; i++) src[i] = (uint8_t)(i * 131 + 7);
    const char *arms[] = {"memcpy", "nt", "memcpy-prefault", "nt-prefault", "memcpy-thp", "nt-thp"};
    const int narms = 6;
    printf("arm\tround\tms\tgbps\tsum\n");
    for (int r = 0; r < rounds; r++) {
        for (int k = 0; k < narms; k++) {
            int a = (k + r) % narms; /* rotate arm order each round */
            uint8_t *dst = mmap(0, total, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
            if (dst == MAP_FAILED) { perror("mmap"); return 1; }
            if (a >= 4) madvise(dst, total, MADV_HUGEPAGE);
            if (a == 2 || a == 3) for (size_t i = 0; i < total; i += 4096) dst[i] = 1;
            double t0 = now();
            for (size_t off = 0; off < total; off += blk) {
                size_t n = total - off < blk ? total - off : blk;
                if (a % 2 == 0) memcpy(dst + off, src, n); else nt_copy(dst + off, src, n);
            }
            if (a % 2 == 1) _mm_sfence();
            double t1 = now();
            uint64_t sum = 0;
            for (size_t i = 0; i < total; i += 4093) sum += dst[i];
            printf("%s\t%d\t%.2f\t%.2f\t%llu\n", arms[a], r, (t1 - t0) * 1e3, total / (t1 - t0) / 1e9, (unsigned long long)sum);
            munmap(dst, total);
        }
    }
    return 0;
}
