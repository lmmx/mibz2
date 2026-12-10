// Check ChatGPT's identity G = K_full + s + M on Wikidata: full right-end induction on run bands vs gap contraction.
#include "bzip_column.hpp"
#include "gapcontract.hpp"
#include <numeric>
int main(int argc,char**argv){
  long long R=0,N=0,Kf=0,Mf=0,Tf=0,G=0,S=0,U=0,bad=0,blocks=0;
  for(int f=1;f<argc;++f){
    std::ifstream src(argv[f],std::ios::binary);
    std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
    Reader in{data,0};std::uint64_t window=0;
    while(in.bit+48<data.size()*8){
      window=((window<<1)|in.read(1))&0xffffffffffffULL;
      if(window!=0x314159265359ULL) continue;
      Column c; try { c=unpack(in); } catch(...) { break; }
      if(c.n<65536) continue;
      std::vector<std::array<long long,3>> bands; for(auto&r:c.runs) bands.push_back({r.dest,r.source,r.len});
      GStats g=gap_contract(bands);
      // full induction: arrows = runs, domain order by e (dest), image order by h (source)
      int r=c.runs.size(); std::vector<Arr> A(r); std::vector<std::pair<long long,int>> dom,img;
      for(int i=0;i<r;i++){A[i].w=c.runs[i].len; dom.push_back({c.runs[i].dest,i}); img.push_back({c.runs[i].source,i});}
      std::sort(dom.begin(),dom.end()); std::sort(img.begin(),img.end());
      DList top(A,true),bot(A,false); for(auto&p:dom) top.push_back(p.second); for(auto&p:img) bot.push_back(p.second);
      long long K=0,M=0,T=0;
      while(top.tail>=0){ int x=top.tail,y=bot.tail; if(x==y){ top.remove(x); bot.remove(x); T++; if(A[x].w>=2) M++; continue; }
        long long a=A[x].w,d=A[y].w, v=std::min(a,d); if(v>=2) M++;
        if(a>d){ A[x].w=a-d; bot.remove(y); bot.insert_after(x,y); K++; }
        else if(d>a){ A[y].w=d-a; top.remove(x); top.insert_after(y,x); K++; }
        else { T++; top.remove(x); bot.remove(y); top.replace(y,x); /* survivor x takes y's domain slot */ } }
      long long Gp = K + g.s + M; if(Gp != g.b+g.s+g.strict) bad++;
      blocks++; R+=r; N+=c.n; Kf+=K; Mf+=M; Tf+=T; G+=g.b+g.s+g.strict; S+=g.s; U+=g.units;
    }
  }
  double r=R; printf("blocks %lld: full induction K %.3f r, closures/ties %.3f r, F=r+K %.3f r, M (cuts >=2 rows) %.3f r, |H&E| %.3f r\n",blocks,Kf/r,Tf/r,(r+Kf)/r,Mf/r,U/r);
  printf("gap G %.4f r; K+s+M %.4f r; F+M-|H&E| %.4f r; blocks violating G=K+s+M: %lld\n",G/r,(Kf+S+Mf)/r,(r+Kf+Mf-U)/r,bad);
}
