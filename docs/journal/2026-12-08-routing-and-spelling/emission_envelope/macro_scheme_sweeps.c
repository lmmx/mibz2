// Alternating Gauss-Seidel sweeps over the BWT macro scheme. A byte q (src[q] >= 0) is resolved in a sweep when its
// source is already resolved at the moment the sweep reaches it. A piece = maximal stretch of consecutive q, in sweep
// direction, all resolved in this sweep, belonging to one phrase (consecutive sources): one sequential copy loop.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(int argc,char**argv){
  FILE*f=fopen(argv[1],"rb"); fseek(f,0,2); long n=ftell(f)/4; rewind(f);
  int*src=malloc(4*n); fread(src,4,n,f); fclose(f);
  char*res=calloc(n,1); long r=0; for(long q=0;q<n;q++) if(src[q]<0){res[q]=1;r++;}
  long left=n-r, pieces=0, sweeps=0; long hist[64]={0};
  while(left>0){
    int dir = (sweeps%2==0)?1:-1; long got=0; long prevq=-2; sweeps++;
    for(long k=0;k<n;k++){ long q = dir>0?k:n-1-k;
      if(res[q]) { prevq=-2; continue; }
      if(res[src[q]]){ res[q]=1; got++;
        int same = (prevq==q-dir) && (src[q]-src[prevq]==q-prevq);
        if(!same) pieces++;
        prevq=q;
      } else prevq=-2;
    }
    left-=got; if(sweeps<64) hist[sweeps]=got;
    if(got==0){printf("stuck\n");return 1;}
  }
  printf("%s: n=%ld r=%ld (r/n %.3f) sweeps=%ld pieces=%ld (%.2f r, %.4f n, %.1f B/piece) copies+literals per byte %.3f\n",
    argv[1],n,r,(double)r/n,sweeps,pieces,(double)pieces/r,(double)pieces/n,(double)(n-r)/pieces,(double)(pieces+r)/n);
  printf("   bytes per sweep:"); for(int i=1;i<=sweeps&&i<12;i++) printf(" %.1f%%",100.0*hist[i]/(n-r)); printf("\n");
  return 0;}
