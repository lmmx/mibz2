#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <immintrin.h>
#include <sys/mman.h>
static double now(){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+t.tv_nsec*1e-9;}
int main(){size_t n=838800784; char*src=malloc(1<<20); memset(src,7,1<<20);
 for(int rep=0;rep<3;rep++){
 char*d=mmap(0,n,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 double t0=now(); for(size_t i=0;i<n;i+=4096) d[i]=1; double t1=now();
 for(size_t i=0;i+(1<<20)<=n;i+=1<<20) memcpy(d+i,src,1<<20); double t2=now();
 for(size_t i=0;i+32<=n;i+=32) _mm256_stream_si256((__m256i*)(d+i),_mm256_set1_epi8(3)); _mm_sfence(); double t3=now();
 munmap(d,n);
 char*e=mmap(0,n,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 double t4=now(); for(size_t i=0;i+(1<<20)<=n;i+=1<<20) memcpy(e+i,src,1<<20); double t5=now(); munmap(e,n);
 printf("fault-only %.3f  memcpy-prefaulted %.3f  nt-store %.3f  memcpy-with-faults %.3f ns/B\n",(t1-t0)/n*1e9,(t2-t1)/n*1e9,(t3-t2)/n*1e9,(t5-t4)/n*1e9);}
}
