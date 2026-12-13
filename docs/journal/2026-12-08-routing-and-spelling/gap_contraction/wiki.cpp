#include "bzip_column.hpp"
#include "gapcontract.hpp"
int main(int argc,char**argv){
  GStats T; long long N=0,blocks=0,w1=0;
  for(int f=1;f<argc;++f){
    std::ifstream src(argv[f],std::ios::binary);
    std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
    Reader in{data,0};std::uint64_t window=0;
    while(in.bit+48<data.size()*8){
      window=((window<<1)|in.read(1))&0xffffffffffffULL;
      if(window!=0x314159265359ULL) continue;
      Column c; try { c=unpack(in); } catch(...) { break; }
      if(c.n<65536) continue;
      std::vector<std::array<long long,3>> bands; for(auto&r:c.runs){ bands.push_back({r.dest,r.source,r.len}); if(r.len==1) w1++; }
      GStats g=gap_contract(bands); blocks++; N+=c.n;
      T.b+=g.b;T.s+=g.s;T.ties+=g.ties;T.strict+=g.strict;T.phases+=g.phases;T.units+=g.units;T.r+=g.r;T.completed+=g.completed; for(int i=0;i<8;i++){T.ph[i]+=g.ph[i];T.phk[i]+=g.phk[i];} T.lall+=g.lall; T.lw1+=g.lw1; T.lport+=g.lport;
    }
  }
  double r=T.r;
  printf("blocks %lld n %lld r %lld (r/n %.4f); width-1 runs %.3f r\n",blocks,N,T.r,r/N,w1/r);
  printf("units (H&E) %.3f r | b %.3f r | s %.3f r | ties %.3f r (= b+s %s) | strict K %.3f r | phases %.3f r\n",T.units/r,T.b/r,T.s/r,T.ties/r,T.ties==T.b+T.s?"ok":"MISMATCH",T.strict/r,T.phases/r);
  const char* nm[]={"","1","2-3","4-7","8-15","16-63","64-255",">=256"}; for(int i=1;i<8;i++) printf("  phase k %-7s phases %.4f r, strict cuts %.4f r (%.1f%% of K)\n",nm[i],T.ph[i]/r,T.phk[i]/r,100.0*T.phk[i]/T.strict);
  printf("losers in phases k>=16: %lld; width 1: %.1f%%; port arrows: %.1f%%\n",T.lall,100.0*T.lw1/T.lall,100.0*T.lport/T.lall);
  printf("gap contraction b+s+K = %.3f r = %.4f n ; plus suppressed splices r-|S| and |S| hops\n",(T.b+T.s+T.strict)/r,(T.b+T.s+T.strict)/(double)N);
}
