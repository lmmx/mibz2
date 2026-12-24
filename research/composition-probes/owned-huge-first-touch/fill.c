// fresh-output constructor: W workers fill consecutive blocks of a fresh mapping.
#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <time.h>
#define E (2ul<<20)
#define B 900000ul
static char*dst;static size_t len;static int W,arm;static long spin_us;static atomic_long nxt;static _Atomic char*st;static char src[1<<16];
static atomic_long waits;
static double now(){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
static void own(size_t a,size_t b){ // arm 2: exactly one thread first-touches each extent
  for(size_t e=a/E;e<=(b-1)/E;e++){char z=0;
    if(atomic_load_explicit(&st[e],memory_order_acquire)==2)continue;
    if(atomic_compare_exchange_strong(&st[e],&z,1)){*(volatile char*)(dst+(e*E>a?e*E:a))=0;atomic_store_explicit(&st[e],2,memory_order_release);}
    else {atomic_fetch_add(&waits,1);while(atomic_load_explicit(&st[e],memory_order_acquire)!=2)__builtin_ia32_pause();}}
}
static void*w(void*_){for(;;){size_t i=atomic_fetch_add(&nxt,1),a=i*B;if(a>=len)return 0;size_t b=a+B<len?a+B:len;
  double t=now()+spin_us/1e3*(0.7+0.6*((i*2654435761u>>16)%100)/100);while(spin_us&&now()<t);
  if(arm==2)own(a,b);
  for(size_t p=a;p<b;p+=sizeof src)memcpy(dst+p,src,b-p<sizeof src?b-p:sizeof src);}}
int main(int c,char**v){arm=atoi(v[1]);W=atoi(v[2]);spin_us=atol(v[3]);len=838800784;memset(src,65,sizeof src);
  char*m=mmap(0,len+E,3,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);dst=(char*)(((size_t)m+E-1)&~(E-1));
  st=calloc(len/E+2,1);if(arm)madvise(dst,(len+E-1)&~(E-1),MADV_HUGEPAGE);else madvise(dst,len,MADV_NOHUGEPAGE);
  struct rusage r0,r;getrusage(0,&r0);double t0=now();pthread_t h[64];
  for(int i=0;i<W;i++)pthread_create(h+i,0,w,0);for(int i=0;i<W;i++)pthread_join(h[i],0);
  double t1=now();getrusage(0,&r);
#define D(f) ((r.f.tv_sec-r0.f.tv_sec)*1e3+(r.f.tv_usec-r0.f.tv_usec)/1e3)
  printf("%d %d %ld wall %.1f sys %.1f user %.1f flt %ld waits %ld extents %zu\n",arm,W,spin_us,t1-t0,D(ru_stime),D(ru_utime),r.ru_minflt-r0.ru_minflt,(long)waits,(len+E-1)/E);}
