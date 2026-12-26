#define _GNU_SOURCE
#include <string.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdatomic.h>
static _Atomic unsigned long big,nbig,sm,mcb,mcn;
void *memset(void *p,int c,size_t n){
  if(n>2048){big+=n;nbig++;}else sm+=n;
  void *d=p; size_t k=n; __asm__ volatile("rep stosb":"+D"(d),"+c"(k):"a"(c):"memory"); return p;}
__attribute__((destructor)) static void e(void){fprintf(stderr,"memset>2048: %lu bytes in %lu; small %lu bytes\n",big,nbig,sm);}
