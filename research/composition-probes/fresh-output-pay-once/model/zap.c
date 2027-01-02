// T workers free K chunks of P pages. who: 0 threads munmap, 1 threads DONTNEED, 2 processes DONTNEED (own mm each), 3 threads user-only spin (control)
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/wait.h>
#include <unistd.h>
#include <time.h>
#include <stdatomic.h>
static double clk(int c){struct timespec t;clock_gettime(c,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
typedef struct{atomic_int nx,go,ready;double b[8],e[8],cpu[8];int n[8];}Sh;static Sh*s;static int K=28,P=512,T,mode;static char*c[4096];
static void work(long id){s->ready++;while(!s->go);double u=clk(CLOCK_THREAD_CPUTIME_ID);s->b[id]=clk(CLOCK_MONOTONIC);int i,n=0;while((i=s->nx++)<K){n++;if(mode==0)munmap(c[i],P*4096L);else if(mode<3)madvise(c[i],P*4096L,MADV_DONTNEED);else for(volatile int q=0;q<30000;q++);}s->e[id]=clk(CLOCK_MONOTONIC);s->cpu[id]=clk(CLOCK_THREAD_CPUTIME_ID)-u;s->n[id]=n;}
static void*th(void*a){work((long)a);return 0;}
static int cmp(const void*a,const void*b){double x=*(double*)a-*(double*)b;return x<0?-1:x>0;}
int main(int n,char**v){T=atoi(v[1]);mode=atoi(v[2]);int R=atoi(v[3]);prctl(41,1,0,0,0);s=mmap(0,sizeof*s,3,MAP_SHARED|MAP_ANONYMOUS,-1,0);double el[1000],cp[1000];int one[1000];
for(int r=0;r<R;r++){s->nx=s->go=s->ready=0;pthread_t p[8];int kid[8];
 if(mode==2){for(long w=0;w<T;w++){if(!(kid[w]=fork())){int k=K/T;for(int i=0;i<k;i++){c[i]=mmap(0,P*4096L,3,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);for(int j=0;j<P;j++)c[i][j*4096L]=1;}s->ready++;while(!s->go);double u=clk(CLOCK_THREAD_CPUTIME_ID);s->b[w]=clk(CLOCK_MONOTONIC);for(int i=0;i<k;i++)madvise(c[i],P*4096L,MADV_DONTNEED);s->e[w]=clk(CLOCK_MONOTONIC);s->cpu[w]=clk(CLOCK_THREAD_CPUTIME_ID)-u;s->n[w]=k;_exit(0);}}
  while(s->ready<T)usleep(100);s->go=1;for(int w=0;w<T;w++)waitpid(kid[w],0,0);}
 else{for(int i=0;i<K;i++){char*z=mmap(0,2*P*4096L,3,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);c[i]=(char*)(((long)z+P*4096L-1)&-(P*4096L));if(mode<3)for(int j=0;j<P;j++)c[i][j*4096L]=1;}
  for(long i=1;i<T;i++)pthread_create(p+i,0,th,(void*)i);while(s->ready<T-1)usleep(100);s->go=1;work(0);for(int i=1;i<T;i++)pthread_join(p[i],0);if(mode)for(int i=0;i<K;i++)munmap(c[i],P*4096L);}
 double b=1e300,e=0,u=0;int m=0;for(int i=0;i<T;i++){if(s->b[i]<b)b=s->b[i];if(s->e[i]>e)e=s->e[i];u+=s->cpu[i];if(s->n[i]>m)m=s->n[i];}el[r]=e-b;cp[r]=u;one[r]=m;}
qsort(el,R,8,cmp);qsort(cp,R,8,cmp);printf("T%d %-22s elapsed min %.3f q1 %.3f med %.3f | cpu min %.3f med %.3f | most by one worker %d of %d\n",T,(char*[]){"threads munmap","threads DONTNEED","processes DONTNEED","control spin"}[mode],el[0],el[R/4],el[R/2],cp[0],cp[R/2],one[R/2],K);}
