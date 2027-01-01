// frag MIB BIG: touch MIB as 4 KiB pages, give back every other page, then take BIG MiB of the free
// 2 MiB blocks as huge pages; hold until killed. A third argument locks the 4 KiB pages in place.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>
int main(int c,char**v){size_t n=atol(v[1])<<20;char*p=mmap(0,n,3,MAP_PRIVATE|MAP_ANONYMOUS|MAP_NORESERVE,-1,0);
 madvise(p,n,MADV_NOHUGEPAGE);for(size_t i=0;i<n;i+=4096)p[i]=1;
 for(size_t i=0;i<n;i+=8192)madvise(p+i,4096,MADV_DONTNEED);
 if(c>3&&mlock2(p,n,MLOCK_ONFAULT)){perror("mlock2");return 1;}
 size_t b=atol(v[2])<<20;char*q=mmap(0,b,3,MAP_PRIVATE|MAP_ANONYMOUS|MAP_NORESERVE,-1,0);madvise(q,b,MADV_HUGEPAGE);
 for(size_t i=0;i<b;i+=4096)q[i]=1;
 puts("held");fflush(stdout);pause();}
