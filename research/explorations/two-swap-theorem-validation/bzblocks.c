/* Independent minimal bzip2 block parser: for every block of every concatenated stream,
   write the BWT last column L (bytes after Huffman, MTF and RUNA/RUNB inversion) and origPtr.
   Output record: u32 n, u32 origPtr, then n bytes of L. Written from the format, not from mibz2. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
static const uint8_t *buf; static size_t len, bitpos;
static uint32_t bits(int k){uint32_t v=0;while(k--){if(bitpos>=len*8){fprintf(stderr,"eof\n");exit(2);}v=(v<<1)|((buf[bitpos>>3]>>(7-(bitpos&7)))&1);bitpos++;}return v;}
static uint64_t bits48(void){uint64_t hi=bits(24);return (hi<<24)|bits(24);}
int main(int argc,char**argv){
  FILE*f=fopen(argv[1],"rb");fseek(f,0,SEEK_END);len=ftell(f);fseek(f,0,SEEK_SET);
  uint8_t*b=malloc(len);if(fread(b,1,len,f)!=len)return 2;fclose(f);buf=b;
  FILE*out=fopen(argv[2],"wb");uint8_t*L=malloc(900000*9+16);int blocks=0;
  while(bitpos+32<=len*8){
    bitpos=(bitpos+7)&~(size_t)7; if(bitpos+32>len*8)break;
    if(bits(8)!='B'||bits(8)!='Z'||bits(8)!='h'){fprintf(stderr,"bad stream\n");return 3;}
    int level=bits(8)-'0'; size_t cap=100000*(size_t)level;
    for(;;){
      uint64_t m=bits48(); bits(32);
      if(m==0x177245385090ULL)break;
      if(m!=0x314159265359ULL){fprintf(stderr,"bad block magic\n");return 4;}
      if(bits(1)){fprintf(stderr,"randomised\n");return 5;}
      uint32_t orig=bits(24);
      int used16=bits(16),nin=0;uint8_t seq[256];
      for(int i=0;i<16;i++)if(used16&(0x8000>>i)){int w=bits(16);for(int j=0;j<16;j++)if(w&(0x8000>>j))seq[nin++]=i*16+j;}
      int alpha=nin+2,ng=bits(3),ns=bits(15);
      uint8_t*selm=malloc(ns),*sel=malloc(ns);
      for(int i=0;i<ns;i++){int j=0;while(bits(1))j++;selm[i]=j;}
      {uint8_t pos[6];for(int i=0;i<ng;i++)pos[i]=i;for(int i=0;i<ns;i++){int v=selm[i],t=pos[v];for(;v>0;v--)pos[v]=pos[v-1];pos[0]=t;sel[i]=t;}}
      int lens[6][258];
      for(int t=0;t<ng;t++){int c=bits(5);for(int i=0;i<alpha;i++){while(bits(1)){if(bits(1))c--;else c++;}lens[t][i]=c;}}
      /* canonical decode tables */
      int perm[6][258],base[6][22],limit[6][22],minl[6],maxl[6];
      for(int t=0;t<ng;t++){int mn=32,mx=0;for(int i=0;i<alpha;i++){if(lens[t][i]<mn)mn=lens[t][i];if(lens[t][i]>mx)mx=lens[t][i];}
        minl[t]=mn;maxl[t]=mx;int pp=0;for(int l=mn;l<=mx;l++)for(int i=0;i<alpha;i++)if(lens[t][i]==l)perm[t][pp++]=i;
        int cnt[22]={0};for(int i=0;i<alpha;i++)cnt[lens[t][i]]++;
        int code=0,idx=0;for(int l=mn;l<=mx;l++){base[t][l]=idx-code;/*symbol index = code+base*/ code+=cnt[l];idx+=cnt[l];limit[t][l]=code-1;code<<=1;}
      }
      uint8_t mtf[256];for(int i=0;i<256;i++)mtf[i]=i;
      size_t n=0;int gi=-1,gleft=0,t=0;uint32_t run=0,rw=1;
      for(;;){
        if(gleft==0){gi++;if(gi>=ns){fprintf(stderr,"selectors\n");return 6;}t=sel[gi];gleft=50;}gleft--;
        int l=minl[t];uint32_t code=bits(l);while(l<=maxl[t]&&(int)code>limit[t][l]){code=(code<<1)|bits(1);l++;}
        if(l>maxl[t]){fprintf(stderr,"bad code\n");return 7;}
        int s=perm[t][code+base[t][l]];
        if(s<=1){run+=(s+1)*rw;rw<<=1;continue;}
        if(run){if(n+run>cap){fprintf(stderr,"overflow\n");return 8;}memset(L+n,seq[mtf[0]],run);n+=run;run=0;rw=1;}
        if(s==alpha-1)break;
        int v=s-1;uint8_t x=mtf[v];memmove(mtf+1,mtf,v);mtf[0]=x;if(n>=cap){fprintf(stderr,"overflow\n");return 8;}L[n++]=seq[x];
      }
      free(selm);free(sel);
      uint32_t hdr[2]={(uint32_t)n,orig};fwrite(hdr,4,2,out);fwrite(L,1,n,out);blocks++;
    }
  }
  fclose(out);fprintf(stderr,"%d blocks\n",blocks);return 0;
}
