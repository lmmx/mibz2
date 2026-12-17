// page provisioning floor: fresh anonymous memory, 4 threads, various provisioning modes
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <pthread.h>
#include <time.h>
#ifndef MADV_POPULATE_WRITE
#define MADV_POPULATE_WRITE 23
#endif
static size_t N = 838800784; static int T=4; static int mode; static char *buf;
static void *work(void *a){ long i=(long)a; size_t q=(N/T)&~4095UL; char*p=buf+i*q; size_t len = (i==T-1)? N-i*q : q;
  if(mode==0){ for(size_t o=0;o<len;o+=4096) p[o]=1; }
  else if(mode==1){ memset(p,1,len); }
  else if(mode==2){ madvise((void*)((size_t)p&~4095UL), (len+4095)&~4095UL, MADV_POPULATE_WRITE); }
  else if(mode==3){ madvise((void*)((size_t)p&~4095UL), (len+4095)&~4095UL, MADV_POPULATE_WRITE); memset(p,1,len);} 
  else if(mode==4){ memset(p,1,len); memset(p,2,len);} // second pass = pure store cost on provisioned memory
  return 0;}
static double now(){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+t.tv_nsec*1e-9;}
int main(int c,char**v){ mode=atoi(v[1]); int thp=atoi(v[2]); T=atoi(v[3]);
  buf=mmap(0,N+(4<<20),PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
  if(thp) madvise(buf,N,MADV_HUGEPAGE);
  struct rusage r0,r1; getrusage(RUSAGE_SELF,&r0); double t0=now();
  pthread_t th[64]; for(long i=0;i<T;i++) pthread_create(&th[i],0,work,(void*)i); for(int i=0;i<T;i++) pthread_join(th[i],0);
  double t1=now(); getrusage(RUSAGE_SELF,&r1);
  double u=(r1.ru_utime.tv_sec-r0.ru_utime.tv_sec)*1e3+(r1.ru_utime.tv_usec-r0.ru_utime.tv_usec)/1e3;
  double s=(r1.ru_stime.tv_sec-r0.ru_stime.tv_sec)*1e3+(r1.ru_stime.tv_usec-r0.ru_stime.tv_usec)/1e3;
  printf("mode %d thp %d T %d wall_ms %.1f user_ms %.1f sys_ms %.1f core_ms %.1f minflt %ld\n",mode,thp,T,(t1-t0)*1e3,u,s,u+s,r1.ru_minflt-r0.ru_minflt);}
