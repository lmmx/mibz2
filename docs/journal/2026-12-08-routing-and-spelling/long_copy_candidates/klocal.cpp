// Own experiment (10 Dec): greedy one-way k-local copy parse on real Wikidata blocks (encoded text).
// At text position p, candidate sources are the text positions of rank neighbours ISA[p]±d, d<=k, that lie
// strictly before p; take the longest forward match (overlap allowed, clipped at n); copy if >= L else spell one byte.
#include "bzip_column.hpp"
#include <numeric>
int main(int argc,char**argv){
  int K[]={1,2}; int LS[]={8,16,64};
  for(int k:K) for(int L:LS){
    long long N=0,R=0,copies=0,copybytes=0,spelled=0,gaps=0;
    for(int f=1;f<argc;++f){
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
        std::vector<int> SA(n),ISA(n); std::vector<unsigned char> T(n); int row=c.primary;
        for(int j=0;j<n;++j){ row=inv[row]; T[j]=sym[row]; SA[row]=(j+1)%n; ISA[(j+1)%n]=row; }
        N+=n; R+=c.runs.size();
        int p=0; bool ingap=false;
        while(p<n){
          int best=0;
          for(int d=-k;d<=k;++d){ if(!d) continue; int y=ISA[p]+d; if(y<0||y>=n) continue; int s=SA[y]; if(s>=p) continue;
            int l=0; while(p+l<n && T[s+l]==T[p+l]) l++; best=std::max(best,l); }
          if(best>=L){ copies++; copybytes+=best; p+=best; ingap=false; }
          else { spelled++; if(!ingap){gaps++; ingap=true;} p++; }
        }
      }
    }
    printf("k=%d L=%2d: coverage %.2f%% | copies %.4f n (%.3f r) | spelled %.4f n in %.4f n gaps\n",k,L,100.0*copybytes/N,(double)copies/N,(double)copies/R,(double)spelled/N,(double)gaps/N);
  }
}
