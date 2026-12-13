#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
int main(void) { const char *names[]={"memcpy","memmove","memset"}; for(int j=0;j<3;j++){void *p=dlsym(RTLD_DEFAULT,names[j]);Dl_info i;dladdr(p,&i);printf("%s %s offset 0x%lx\n",names[j],i.dli_fname,(unsigned long)p-(unsigned long)i.dli_fbase);} }
