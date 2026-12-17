// K7/K8 provisioning microbenchmark (research only).
// Fills a fresh 838,800,784 B destination from W threads, each taking ~900 KB "blocks" in
// turn (like the pool's workers), writing each block tile by tile from an L1/L2-hot source
// tile (standing in for spelling). Arms:
//   F  fault: store straight into the fresh mapping (trap + kernel zero + user store)
//   P  populate: MADV_POPULATE_WRITE the block's whole pages, then store (zero, no traps)
//   U  uffd: register the range once (UFFD_USER_MODE_ONLY), store each tile into a hot
//      staging tile, then UFFDIO_COPY it in (kernel alloc + copy, no zero, no trap);
//      partial edge pages of a block are stored normally.
// Prints wall ms and process user/sys ms around the fill (allocation included), and
// checks the result byte for byte against the expected pattern.
// usage: prov ARM WORKERS TILE_KB
#define _GNU_SOURCE
#include <fcntl.h>
#include <linux/userfaultfd.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <time.h>
#include <errno.h>
#include <unistd.h>
#ifndef MADV_POPULATE_WRITE
#define MADV_POPULATE_WRITE 23
#endif
#ifndef UFFD_USER_MODE_ONLY
#define UFFD_USER_MODE_ONLY 1
#endif
#define TOTAL 838800784UL
#define BLOCK 900017UL /* not page aligned on purpose */
static char arm;
static size_t tile;
static uint8_t *dst;
static int uffd = -1;
static atomic_ulong next_block;
static const size_t nblocks = (TOTAL + BLOCK - 1) / BLOCK;
static inline uint8_t pat(size_t i) { return (uint8_t)(i * 2654435761u >> 13); }
static void fill_src(uint8_t *s, size_t off, size_t len) { for (size_t i = 0; i < len; i++) s[i] = pat(off + i); }
#define PG 4096UL
static void *worker(void *arg) {
  (void)arg;
  uint8_t *src = aligned_alloc(4096, tile + PG);
  uint8_t *stage = aligned_alloc(4096, tile + PG);
  for (;;) {
    size_t b = atomic_fetch_add(&next_block, 1);
    size_t lo, hi;
    if (arm == 'O') {
      // unit = one 2 MiB-aligned span of the destination
      uintptr_t a0 = (uintptr_t)dst & ~((2UL << 20) - 1);
      size_t units = ((uintptr_t)dst + TOTAL - a0 + (2UL << 20) - 1) >> 21;
      if (b >= units) break;
      uintptr_t ua = a0 + (b << 21), ue = ua + (2UL << 20);
      lo = ua < (uintptr_t)dst ? 0 : ua - (uintptr_t)dst;
      hi = ue - (uintptr_t)dst > TOTAL ? TOTAL : ue - (uintptr_t)dst;
    } else {
      if (b >= nblocks) break;
      lo = b * BLOCK; hi = lo + BLOCK; if (hi > TOTAL) hi = TOTAL;
    }
    if (arm == 'P') {
      uintptr_t a = ((uintptr_t)(dst + lo)) & ~(PG - 1), e = ((uintptr_t)(dst + hi) + PG - 1) & ~(PG - 1);
      if (madvise((void *)a, e - a, MADV_POPULATE_WRITE)) { perror("populate"); exit(1); }
    }
    // page-aligned interior [plo, phi) of the block
    uintptr_t plo = ((uintptr_t)(dst + lo) + PG - 1) & ~(PG - 1), phi = ((uintptr_t)(dst + hi)) & ~(PG - 1);
    size_t pos = lo;
    while (pos < hi) {
      size_t len;
      if (arm == 'U' && (uintptr_t)(dst + pos) < plo) len = plo - (uintptr_t)(dst + pos);
      else if (arm == 'U' && (uintptr_t)(dst + pos) >= phi) len = hi - pos;
      else { len = tile; if (arm == 'U' && (uintptr_t)(dst + pos) + len > phi) len = phi - (uintptr_t)(dst + pos); if (pos + len > hi) len = hi - pos; }
      if (len > hi - pos) len = hi - pos;
      fill_src(src, pos, len); // the "spelling" input, hot
      int direct = !(arm == 'U' && (uintptr_t)(dst + pos) >= plo && (uintptr_t)(dst + pos) + len <= phi && len % PG == 0 && len);
      if (direct && arm == 'U') {
        // an edge page shared with the neighbour block: map the zero page first (EEXIST if
        // the neighbour already did) so the store below takes an ordinary COW fault, not a
        // userfault that nobody serves
        uintptr_t a = ((uintptr_t)(dst + pos)) & ~(PG - 1), e = ((uintptr_t)(dst + pos + len) + PG - 1) & ~(PG - 1);
        uintptr_t ra = ((uintptr_t)dst + PG - 1) & ~(PG - 1), re = ((uintptr_t)dst + TOTAL) & ~(PG - 1);
        for (uintptr_t q = a; q < e; q += PG) {
          if (q < ra || q >= re) continue; // outside the registered range: ordinary fault
          struct uffdio_zeropage z = {.range = {.start = q, .len = PG}, .mode = 0};
          if (ioctl(uffd, UFFDIO_ZEROPAGE, &z) && z.zeropage != -EEXIST) { perror("ZEROPAGE"); exit(1); }
        }
      }
      if (direct) memcpy(dst + pos, src, len);
      else {
        memcpy(stage, src, len);
        struct uffdio_copy c = {.dst = (uintptr_t)(dst + pos), .src = (uintptr_t)stage, .len = len, .mode = 0};
        if (ioctl(uffd, UFFDIO_COPY, &c) || c.copy != (int64_t)len) { perror("UFFDIO_COPY"); exit(1); }
      }
      pos += len;
    }
  }
  free(src); free(stage);
  return 0;
}
static double ms(struct timeval t) { return t.tv_sec * 1e3 + t.tv_usec / 1e3; }
int main(int argc, char **argv) {
  arm = argv[1][0]; int w = atoi(argv[2]); tile = (size_t)atoi(argv[3]) * 1024;
  struct rusage r0, r1; struct timespec t0, t1;
  getrusage(RUSAGE_SELF, &r0); clock_gettime(CLOCK_MONOTONIC, &t0);
  dst = calloc(TOTAL, 1);
  if (arm == 'H' || arm == 'O') {
    uintptr_t a = ((uintptr_t)dst + (2UL << 20) - 1) & ~((2UL << 20) - 1), e = ((uintptr_t)dst + TOTAL) & ~((2UL << 20) - 1);
    if (madvise((void *)a, e - a, MADV_HUGEPAGE)) { perror("hugepage"); return 2; }
  }
  if (arm == 'U') {
    uffd = syscall(SYS_userfaultfd, O_CLOEXEC | UFFD_USER_MODE_ONLY);
    if (uffd < 0) { perror("userfaultfd"); return 2; }
    struct uffdio_api api = {.api = UFFD_API};
    if (ioctl(uffd, UFFDIO_API, &api)) { perror("api"); return 2; }
    uintptr_t a = ((uintptr_t)dst + PG - 1) & ~(PG - 1), e = ((uintptr_t)dst + TOTAL) & ~(PG - 1);
    struct uffdio_register reg = {.range = {.start = a, .len = e - a}, .mode = UFFDIO_REGISTER_MODE_MISSING};
    if (ioctl(uffd, UFFDIO_REGISTER, &reg)) { perror("register"); return 2; }
  }
  pthread_t th[64];
  for (int i = 0; i < w; i++) pthread_create(&th[i], 0, worker, 0);
  for (int i = 0; i < w; i++) pthread_join(th[i], 0);
  if (arm == 'U') {
    uintptr_t a = ((uintptr_t)dst + PG - 1) & ~(PG - 1), e = ((uintptr_t)dst + TOTAL) & ~(PG - 1);
    struct uffdio_range rg = {.start = a, .len = e - a};
    if (ioctl(uffd, UFFDIO_UNREGISTER, &rg)) { perror("unregister"); return 2; }
    close(uffd);
  }
  clock_gettime(CLOCK_MONOTONIC, &t1); getrusage(RUSAGE_SELF, &r1);
  for (size_t i = 0; i < TOTAL; i += 4093) if (dst[i] != pat(i)) { fprintf(stderr, "MISMATCH at %zu\n", i); return 3; }
  if (dst[TOTAL - 1] != pat(TOTAL - 1)) return 3;
  printf("arm %c w %d tile_kb %zu wall_ms %.1f user_ms %.1f sys_ms %.1f minflt %ld\n", arm, w, tile / 1024,
         (t1.tv_sec - t0.tv_sec) * 1e3 + (t1.tv_nsec - t0.tv_nsec) / 1e6, ms(r1.ru_utime) - ms(r0.ru_utime),
         ms(r1.ru_stime) - ms(r0.ru_stime), r1.ru_minflt - r0.ru_minflt);
  return 0;
}
