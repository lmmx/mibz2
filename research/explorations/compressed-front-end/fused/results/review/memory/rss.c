#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/wait.h>
#include <sys/resource.h>
int main(int c,char**v){pid_t p=fork();if(!p){int d=open("/dev/null",1);dup2(d,1);execv(v[1],v+1);_exit(9);}int s;struct rusage r;wait4(p,&s,0,&r);if(s)return 1;printf("%ld %ld\n",r.ru_maxrss,r.ru_minflt);return 0;}
