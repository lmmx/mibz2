// Linux glibc only. Observe one allocation size in a fresh process.
#include <time.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
extern void *__libc_calloc(size_t,size_t);
extern void __libc_free(void*);
static _Atomic(void *) slab;
static _Atomic unsigned hits,drops;
static _Atomic unsigned long alloc_ns, free_ns;
static size_t target;
static unsigned long now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return 1000000000ul*t.tv_sec+t.tv_nsec;
}
__attribute__((constructor)) static void init(void) {
    const char *s=getenv("SLAB_BYTES");
    if (s) target=strtoul(s,NULL,10);
}
void *calloc(size_t n,size_t size) {
    if (!target || size==0 || target/size!=n || target%size) return __libc_calloc(n,size);
    unsigned long t=now();
    void *p=__libc_calloc(n,size);
    alloc_ns+=now()-t;
    if(p) { slab=p; ++hits; }
    return p;
}
void free(void *p) {
    if (!p || slab!=p) { __libc_free(p); return; }
    slab=NULL;
    unsigned long t=now();
    __libc_free(p);
    free_ns+=now()-t;
    ++drops;
}
__attribute__((destructor)) static void report(void) {
    fprintf(stderr,"%zu,%u,%u,%lu,%lu\n",target,hits,drops,alloc_ns,free_ns);
}
