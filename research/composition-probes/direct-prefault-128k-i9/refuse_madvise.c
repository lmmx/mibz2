#define _GNU_SOURCE
#include <errno.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <dlfcn.h>

/*
 * Test-only LD_PRELOAD interposer for madvise(..., MADV_POPULATE_WRITE).
 * Environment variables:
 *   REFUSE_MADVISE_ERRNO: errno to return on refusal (default: ENOMEM=12).
 *   REFUSE_AFTER: number of MADV_POPULATE_WRITE calls to pass through before refusing (default: 0).
 */
static int (*real_madvise)(void *, size_t, int) = NULL;
static long mpw_seen = 0;

int madvise(void *addr, size_t length, int advice) {
    if (!real_madvise) {
        real_madvise = (int (*)(void *, size_t, int))dlsym(RTLD_NEXT, "madvise");
    }
    if (advice == 23 /* MADV_POPULATE_WRITE */) {
        const char *after_env = getenv("REFUSE_AFTER");
        long refuse_after = after_env ? strtol(after_env, NULL, 10) : 0;
        long idx = __sync_fetch_and_add(&mpw_seen, 1);
        if (idx >= refuse_after) {
            const char *err_env = getenv("REFUSE_MADVISE_ERRNO");
            errno = err_env ? (int)strtol(err_env, NULL, 10) : ENOMEM;
            return -1;
        }
    }
    return real_madvise(addr, length, advice);
}
