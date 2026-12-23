// LD_PRELOAD for `checks refuse`: every mremap fails with ENOMEM. Test use only.
#include <errno.h>
#include <stddef.h>
void *mremap(void *a, size_t old, size_t new_, int flags, ...) {
  (void)a, (void)old, (void)new_, (void)flags;
  errno = ENOMEM;
  return (void *)-1;
}
