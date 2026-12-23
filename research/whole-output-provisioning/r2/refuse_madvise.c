/* LD_PRELOAD: refuse every populate request with $REFUSE_ERRNO, pass other advice through. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <unistd.h>
int madvise(void *a, size_t n, int advice) {
  const char *e = getenv("REFUSE_ERRNO");
  if (advice == 23 && e) { errno = atoi(e); return -1; }
  return syscall(SYS_madvise, a, n, advice);
}
