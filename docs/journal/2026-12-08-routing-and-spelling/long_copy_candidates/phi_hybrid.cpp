// Own experiment (10 Dec): long Φ-copies plus LF-spelled gaps on real Wikidata blocks.
// A phrase (Φ-chain) of length >= L is a copy T[q..q+len) <- T[Φ(q)..); everything else is a gap
// spelled by an LF walk that starts at the row of the following long phrase. Reports the work inventory
// and how many text-order passes resolve every copy (gaps written first).
#include "bzip_column.hpp"
#include <numeric>
int main(int argc,char**argv){
  const int THS[]={8,16,32,64};
  for(int L:THS){
    long long blocks=0,N=0,R=0,nlong=0,gapbytes=0,gaps=0,copybytes=0,fwdbytes=0,passmax=0; long long passbytes[64]={0};
    long long maxdepth=0;
    for(int f=2;f<argc;++f){
      std::ifstream src(argv[f],std::ios::binary);
      std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
      Reader in{data,0};std::uint64_t window=0;
      while(in.bit+48<data.size()*8){
        window=((window<<1)|in.read(1))&0xffffffffffffULL;
        if(window!=0x314159265359ULL) continue;
        Column c; try { c=unpack(in); } catch(...) { break; }
        if(c.n<65536) continue;
        int n=c.n; std::vector<unsigned> inv(n);
        for(auto run:c.runs) for(int i=0;i<run.len;++i) inv[run.dest+i]=run.source+i;
        std::vector<int> SA(n),ISA(n); int row=c.primary;
        for(int j=0;j<n;++j){ row=inv[row]; SA[row]=(j+1)%n; ISA[(j+1)%n]=row; }
        std::vector<std::pair<int,int>> ph;
        for(auto run:c.runs) if(run.source>0) ph.push_back({SA[run.source],SA[run.source-1]});
        ph.push_back({0,-1}); std::sort(ph.begin(),ph.end());
        blocks++; N+=n; R+=c.runs.size();
        // src[x] = source byte for x in a long phrase, -1 for gap bytes
        std::vector<int> srcpos(n,-1);
        for(size_t i=0;i<ph.size();++i){
          int q=ph[i].first,e=(i+1<ph.size()?ph[i+1].first:n),len=e-q,s=ph[i].second;
          if(len>=L && s>=0){ nlong++; copybytes+=len; if(s<q) fwdbytes+=len; for(int k=0;k<len;++k) srcpos[q+k]=s+k; }
        }
        for(int x=0;x<n;++x) if(srcpos[x]<0){ gapbytes++; if(x==0||srcpos[x-1]>=0) gaps++; }
        // depth along SA order: depth[row]=0 for gap, else depth[row-1]+1 (source is the SA predecessor)
        std::vector<int> depth(n,0);
        for(int y=0;y<n;++y){ int x=SA[y]; if(srcpos[x]>=0){ depth[y]=(y>0?depth[y-1]:0)+1; maxdepth=std::max<long long>(maxdepth,depth[y]); } }
        // text-order passes: done[x] after gaps; each pass scans phrases in text order, byte-wise copy if source done
        std::vector<char> done(n,0); for(int x=0;x<n;++x) if(srcpos[x]<0) done[x]=1;
        long long left=copybytes>0?0:0; for(int x=0;x<n;++x) if(!done[x]) left++;
        int pass=0;
        while(left>0 && pass<63){
          pass++; long long got=0;
          for(int x=0;x<n;++x) if(!done[x] && done[srcpos[x]]){ done[x]=1; got++; }
          passbytes[pass]+=got; left-=got; if(got==0) break;
        }
        passmax=std::max<long long>(passmax,pass);
      }
    }
    printf("L=%2d blocks %lld: long phrases %.3f%% of r (%.5f n) | copy bytes %.2f%% n (earlier-source %.2f%% n) | gap bytes %.2f%% n in %.5f n gaps | max SA-depth %lld | passes max %lld:",
      L,blocks,100.0*nlong/R,(double)nlong/N,100.0*copybytes/N,100.0*fwdbytes/N,100.0*gapbytes/N,(double)gaps/N,maxdepth,passmax);
    for(int p=1;p<=passmax&&p<8;++p) printf(" p%d %.2f%%",p,100.0*passbytes[p]/N); printf("\n");
  }
}
