// Own experiment (10 Dec): after a one-way k=1 greedy parse (copies >= L from earlier rank neighbours),
// can the spelled gaps be filled by a second pass that copies from LATER rank neighbours already written?
// For every gap byte x, d(x) = distance in rank (SA) order to the nearest byte written by pass 1 within the
// same F-letter bucket (T equal along that path). Pass-2 pieces: maximal runs of consecutive gap bytes that
// copy from a pass-1 byte at rank offset ±1 with constant text shift.
#include "bzip_column.hpp"
#include <numeric>
int main(int argc,char**argv){
  int L=atoi(argv[1]);
  long long seedbin[5]={0},seedhead[5]={0},chainsHit=0,chainBytes=0,longHit=0,longBytes=0,longSeeds=0; long long N=0,R=0,gapb=0,d1=0,d2=0,d4=0,d16=0,pieces=0,firstpass=0,seedsrc=0,spellx=0;
  for(int f=2;f<argc;++f){
    std::ifstream src(argv[f],std::ios::binary);
    std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
    Reader in{data,0};std::uint64_t window=0;
    while(in.bit+48<data.size()*8){
      window=((window<<1)|in.read(1))&0xffffffffffffULL;
      if(window!=0x314159265359ULL) continue;
      Column c; try { c=unpack(in); } catch(...) { break; }
      if(c.n<65536) continue;
      int n=c.n; std::vector<unsigned> inv(n); std::vector<unsigned char> sym(n);
      for(auto run:c.runs) for(int i=0;i<run.len;++i){ inv[run.dest+i]=run.source+i; sym[run.source+i]=run.symbol; }
      std::vector<int> SA(n),ISA(n); std::vector<unsigned char> T(n),F(n); int row=c.primary;
      for(int j=0;j<n;++j){ row=inv[row]; T[j]=sym[row]; SA[row]=(j+1)%n; ISA[(j+1)%n]=row; }
      for(int y=0;y<n;++y) F[y]=T[SA[y]];
      N+=n; R+=c.runs.size();
      std::vector<char> w(n,0); int p=0; std::vector<std::array<int,3>> cp;
      while(p<n){ int best=0;
        for(int d=-1;d<=1;d+=2){ int y=ISA[p]+d; if(y<0||y>=n) continue; int s=SA[y]; if(s>=p) continue;
          int l=0; while(p+l<n && T[s+l]==T[p+l]) l++; best=std::max(best,l); }
        if(best>=L){ int bs=-1; for(int d=-1;d<=1;d+=2){ int y=ISA[p]+d; if(y<0||y>=n) continue; int s2=SA[y]; if(s2>=p) continue; int l=0; while(p+l<n && T[s2+l]==T[p+l]) l++; if(l==best){bs=s2;break;} }
          cp.push_back({bs,p,best}); for(int k=0;k<best;++k) w[p+k]=1; firstpass+=best; p+=best; } else p++; }
      // rank distance to nearest written byte inside the same F bucket
      std::vector<int> dl(n,1<<30),dr(n,1<<30);
      for(int y=0;y<n;++y){ int x=SA[y]; if(w[x]) dl[y]=0; else if(y>0&&F[y-1]==F[y]&&dl[y-1]<(1<<30)) dl[y]=dl[y-1]+1; }
      for(int y=n-1;y>=0;--y){ int x=SA[y]; if(w[x]) dr[y]=0; else if(y+1<n&&F[y+1]==F[y]&&dr[y+1]<(1<<30)) dr[y]=dr[y+1]+1; }
      std::vector<char> spell(n,0);
      for(int x=0;x<n;++x) if(!w[x]){ int y=ISA[x]; if(std::min(dl[y],dr[y])>1) spell[x]=1; }
      for(auto&c3:cp){ int s0=c3[0],p0=c3[1],l0=c3[2]; int lim=std::min(l0,p0-s0); for(int k=0;k<lim;++k) if(!w[s0+k] && !spell[s0+k]){ spell[s0+k]=1; seedsrc++; } }
      for(int x=0;x<n;++x) spellx+=spell[x];
      { std::vector<int> st; for(int y=0;y<n;++y) if(y==0||sym[y]!=sym[y-1]) st.push_back(SA[y]); std::sort(st.begin(),st.end());
        // cyclic phrases: [st[i], st[i+1]) and the wrap [st.back(), n) + [0, st[0])
        size_t P=st.size();
        for(size_t i=0;i<P;++i){ int q=st[i]; int len = (i+1<P? st[i+1]-q : n-q+st[0]); int bin = len==1?0: len<4?1: len<16?2: len<64?3:4;
          long long cnt=0; for(int t=0;t<len;++t){ int x=(q+t)%n; if(spell[x]){ cnt++; seedbin[bin]++; if(t==0) seedhead[bin]++; } }
          if(cnt){ chainsHit++; chainBytes+=len; if(len>=16){ longHit++; longBytes+=len; longSeeds+=cnt; } } } }
      int prevdir=0,prevshift=0;
      for(int x=0;x<n;++x){ if(w[x]){prevdir=0;continue;} gapb++; int y=ISA[x]; int d=std::min(dl[y],dr[y]);
        if(d<=1)d1++; if(d<=2)d2++; if(d<=4)d4++; if(d<=16)d16++;
        int dir=0,shift=0; if(dl[y]==1){dir=-1;shift=SA[y-1]-x;} else if(dr[y]==1){dir=1;shift=SA[y+1]-x;}
        if(dir==0){prevdir=0;continue;}
        if(!(dir==prevdir&&shift==prevshift)) pieces++; prevdir=dir; prevshift=shift; }
    }
  }
  const char* nm[]={"1","2-3","4-15","16-63",">=64"}; for(int i=0;i<5;i++) printf("seed bytes in phi-phrases of length %-5s: %.2f%% n (phrase-head bytes among them %.2f%% n)\n",nm[i],100.0*seedbin[i]/N,100.0*seedhead[i]/N);
  printf("phi-phrases holding >=1 seed: %.4f n (%.3f r), total length %.2f%% n; long (>=16) such phrases %.4f n (%.3f r), length %.2f%% n holding %.2f%% n seeds\n",(double)chainsHit/N,(double)chainsHit/R,100.0*chainBytes/N,(double)longHit/N,(double)longHit/R,100.0*longBytes/N,100.0*longSeeds/N);
  printf("executable two-wave (seed formula): spelled %.2f%% n (of which gap bytes used as pass-1 sources %.2f%% n); executable coverage %.2f%% n\n",100.0*spellx/N,100.0*seedsrc/N,100.0-100.0*spellx/N);
  printf("L=%d: pass-1 coverage %.2f%% n; gap bytes %.2f%% n. Gap bytes with a pass-1 byte at rank distance <=1: %.2f%%, <=2: %.2f%%, <=4: %.2f%%, <=16: %.2f%% of gap bytes. Pass-2 pieces (d=1, constant shift): %.5f n (%.3f r)\n",
    L,100.0*firstpass/N,100.0*gapb/N,100.0*d1/gapb,100.0*d2/gapb,100.0*d4/gapb,100.0*d16/gapb,(double)pieces/N,(double)pieces/R);
}
