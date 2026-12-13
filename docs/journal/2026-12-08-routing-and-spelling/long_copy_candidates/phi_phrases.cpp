// Own experiment (10 Dec): Φ-phrase (r-index copy) structure of real Wikidata blocks.
// For every run top y>0 (L[y]!=L[y-1]) the phrase start q=SA[y] copies from Φ(q)=SA[y-1] until the next
// phrase start in text order. Reports phrase-length coverage, earlier-source share and sample counts.
#include "bzip_column.hpp"
#include <numeric>
#include <map>
int main(int argc,char**argv){
  long long blocks=0,N=0,R=0; const int TH[]={16,64,256,1024};
  long long cntL[4]={0},bytesL[4]={0},fwdBytesL[4]={0},fwdCntL[4]={0}; long long fwdBytes=0;
  std::map<int,long long> lenhist;
  for(int f=1;f<argc;++f){
    std::ifstream src(argv[f],std::ios::binary);
    std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
    Reader in{data,0};std::uint64_t window=0;
    while(in.bit+48<data.size()*8){
      window=((window<<1)|in.read(1))&0xffffffffffffULL;
      if(window!=0x314159265359ULL) continue;
      Column c; try { c=unpack(in); } catch(...) { break; }
      if(c.n<65536) continue;
      checked_bytes(c);
      int n=c.n; std::vector<unsigned> inv(n); std::vector<unsigned char> Lsym(n);
      for(auto run:c.runs) for(int i=0;i<run.len;++i){ inv[run.dest+i]=run.source+i; Lsym[run.source+i]=run.symbol; }
      std::vector<int> SA(n); int row=c.primary;
      for(int j=0;j<n;++j){ row=inv[row]; SA[row]=(j+1)%n; }
      std::vector<std::pair<int,int>> ph; // (q, phi(q))
      for(auto run:c.runs) if(run.source>0) ph.push_back({SA[run.source],SA[run.source-1]});
      ph.push_back({0,-1}); // text start (row primary) opens a phrase with no source
      std::sort(ph.begin(),ph.end());
      blocks++; N+=n; R+=c.runs.size();
      for(size_t i=0;i<ph.size();++i){
        int q=ph[i].first, e=(i+1<ph.size()?ph[i+1].first:n), len=e-q, s=ph[i].second;
        lenhist[std::min(len,4096)]++;
        bool fwd = s>=0 && s<q;
        if(fwd) fwdBytes+=len;
        for(int k=0;k<4;++k) if(len>=TH[k]){cntL[k]++;bytesL[k]+=len; if(fwd){fwdCntL[k]++;fwdBytesL[k]+=len;}}
      }
    }
  }
  printf("blocks %lld n %lld r %lld r/n %.4f mean phrase %.2f\n",blocks,N,R,(double)R/N,(double)N/R);
  printf("earlier-source phrase bytes: %.2f%% of n\n",100.0*fwdBytes/N);
  for(int k=0;k<4;++k) printf("len>=%4d: phrases %.2f%% of r, bytes %.2f%% of n; earlier-source: phrases %.2f%% of r, bytes %.2f%% of n\n",
     TH[k],100.0*cntL[k]/R,100.0*bytesL[k]/N,100.0*fwdCntL[k]/R,100.0*fwdBytesL[k]/N);
  long long acc=0; printf("length quantiles (by phrase):");
  long long tot=0; for(auto&kv:lenhist) tot+=kv.second;
  double qs[]={0.25,0.5,0.75,0.9,0.99}; int qi=0;
  for(auto&kv:lenhist){ acc+=kv.second; while(qi<5 && acc>=qs[qi]*tot){ printf(" p%g=%d",qs[qi]*100,kv.first); qi++; } }
  printf("\n");
}
