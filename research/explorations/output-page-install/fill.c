#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <unistd.h>
#include <pthread.h>
#include <fcntl.h>
#include <errno.h>
#include <time.h>
#include <sys/mman.h>
#include <sys/ioctl.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <linux/userfaultfd.h>
#ifndef UFFD_USER_MODE_ONLY
#define UFFD_USER_MODE_ONLY 1
#endif
static double now(){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
static size_t N=838860800,TILE; static int T,mode,uf,mf; static char*dst; static size_t nextp; 
#define BLK (900*1024)
static void*w(void*a){
  char*t; posix_memalign((void**)&t,4096,1<<20); memset(t,1,1<<20);
  for(;;){ size_t o=__atomic_fetch_add(&nextp,BLK,__ATOMIC_RELAXED); if(o>=N)break; size_t e=o+BLK; if(e>N)e=N;
    for(size_t p=o;p<e;p+=TILE){ size_t l=e-p<TILE?e-p:TILE;
      if(mode==0||mode==3){ memset(dst+p,(int)(p>>12)|1,l);}          // direct store
      else { memset(t,(int)(p>>12)|1,l);
        if(mode==1){struct uffdio_copy c={.dst=(uintptr_t)dst+p,.src=(uintptr_t)t,.len=l,.mode=UFFDIO_COPY_MODE_DONTWAKE};
          while(ioctl(uf,UFFDIO_COPY,&c)){ if(errno==EAGAIN&&c.copy>0){c.dst+=c.copy;c.src+=c.copy;c.len-=c.copy;c.copy=0;continue;} if(errno==EAGAIN)continue; perror("copy");exit(1);} }
        else if(mode==2){ if(pwrite(mf,t,l,p)!=(ssize_t)l){perror("pw");exit(1);} }
      }}}
  free(t); return 0;}
int main(int c,char**v){ mode=atoi(v[1]);T=atoi(v[2]);TILE=atol(v[3])*1024;
  double t0=now(); 
  if(mode==2){mf=memfd_create("x",0); if(ftruncate(mf,N))return 1;} 
  else { dst=mmap(0,N,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS|MAP_NORESERVE,-1,0);
    if(getenv("NH"))madvise(dst,N,MADV_NOHUGEPAGE); if(mode==3){memset(dst,0,N);t0=now();}
    if(mode==1){ uf=syscall(SYS_userfaultfd,O_CLOEXEC|UFFD_USER_MODE_ONLY); if(uf<0){perror("uffd");return 1;}
      struct uffdio_api a={.api=UFFD_API}; if(ioctl(uf,UFFDIO_API,&a)){perror("api");return 1;}
      struct uffdio_register r={.range={(uintptr_t)dst,N},.mode=UFFDIO_REGISTER_MODE_MISSING}; if(ioctl(uf,UFFDIO_REGISTER,&r)){perror("reg");return 1;} } }
  struct rusage r0,r1; getrusage(RUSAGE_SELF,&r0);
  pthread_t h[64]; for(int i=1;i<T;i++)pthread_create(h+i,0,w,0); w(0); for(int i=1;i<T;i++)pthread_join(h[i],0);
  if(mode==1){struct uffdio_range r={(uintptr_t)dst,N}; ioctl(uf,UFFDIO_UNREGISTER,&r); close(uf);}
  if(mode==2){dst=mmap(0,N,PROT_READ|PROT_WRITE,MAP_SHARED,mf,0);}
  double t1=now(); getrusage(RUSAGE_SELF,&r1);
  uint64_t s=0; for(size_t i=0;i<N;i+=4096)s+=(unsigned char)dst[i]; double t2=now();
  uint64_t want=0; for(size_t i=0;i<N;i+=4096){size_t p=i/BLK*BLK;p+=(i-p)/TILE*TILE;want+=(unsigned char)((int)(p>>12)|1);} if(want!=s)puts("BAD");
  #define D(f) ((r1.f.tv_sec-r0.f.tv_sec)*1e3+(r1.f.tv_usec-r0.f.tv_usec)/1e3)
  printf("mode %d T %d tile %4zuK fill %7.1f ms  read %5.1f usr %6.1f sys %6.1f flt %ld\n",mode,T,TILE>>10,t1-t0,t2-t1,D(ru_utime),D(ru_stime),r1.ru_minflt-r0.ru_minflt);}
