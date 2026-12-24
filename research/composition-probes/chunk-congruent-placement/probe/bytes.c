#define _GNU_SOURCE
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdatomic.h>
#include <link.h>
#define N 65536
static struct {_Atomic(void*) k; atomic_ulong n,b;} t[3][N];
static uintptr_t base;
static int cb(struct dl_phdr_info*i,size_t s,void*d){ if(!base) base=i->dlpi_addr; return 1;}
static void rec(int w,void*r,size_t n){ size_t lg=n?64-__builtin_clzl(n):0; uintptr_t key=(uintptr_t)r*64+lg; size_t h=(key*0x9E3779B97F4A7C15ul)>>48;
 for(;;h=(h+1)&(N-1)){ void*k=atomic_load(&t[w][h].k); if(k==(void*)key)break; if(!k){void*z=0; if(atomic_compare_exchange_strong(&t[w][h].k,&z,(void*)key)||z==(void*)key)break;}}
 atomic_fetch_add(&t[w][h].n,1);atomic_fetch_add(&t[w][h].b,n);}
void*memset(void*d,int c,size_t n){rec(0,__builtin_return_address(0),n); void*r=d; size_t m=n; __asm__ volatile("rep stosb":"+D"(d),"+c"(m):"a"(c):"memory");return r;}
void*memcpy(void*d,const void*s,size_t n){rec(1,__builtin_return_address(0),n);void*r=d; __asm__ volatile("rep movsb":"+D"(d),"+S"(s),"+c"(n)::"memory");return r;}
void*memmove(void*d,const void*s,size_t n){rec(2,__builtin_return_address(0),n);void*r=d; if((char*)d<=(char*)s||(char*)d>=(char*)s+n){__asm__ volatile("rep movsb":"+D"(d),"+S"(s),"+c"(n)::"memory");}else{for(size_t i=n;i--;)((volatile char*)d)[i]=((char*)s)[i];}return r;}
__attribute__((destructor)) static void fin(){dl_iterate_phdr(cb,0);const char*nm[]={"set","cpy","mov"};FILE*f=fopen(getenv("SHIM_OUT"),"w");for(int w=0;w<3;w++)for(int i=0;i<N;i++){uintptr_t k=(uintptr_t)t[w][i].k;if(k)fprintf(f,"%s %lx %lu %lu %lu\n",nm[w],(k>>6)-base,k&63,t[w][i].n,t[w][i].b);}fclose(f);}
