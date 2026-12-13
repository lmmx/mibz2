// Port of selective_phi/tail_jump.py `retained_walk` (counts only) to the 233 Wikidata blocks.
// Open's unrefined retained set R = {rows of L-runs of width <= LIMIT} + {primary}; first-return graph in rank space;
// rank-consecutive retained rows with identical word and consecutive successors continue a strip; the walk publishes a
// source interval at each cut and jumps when it reaches the rank-adjacent destination. Barriers (anchors) clear the table.
#include "bzip_column.hpp"
#include <numeric>
#include <unordered_map>
struct Cache { int sets, ways; std::vector<long long> tag; std::vector<long long> age; long long t=0, miss=0, acc=0;
  Cache(int s_,int w_):sets(s_),ways(w_),tag((size_t)s_*w_,-1),age((size_t)s_*w_,0){}
  void reset(){ std::fill(tag.begin(),tag.end(),-1); }
  void touch(long long line){ acc++; int set=line%sets; size_t b=(size_t)set*ways; t++; int lru=0; for(int w=0;w<ways;w++){ if(tag[b+w]==line){ age[b+w]=t; return; } if(age[b+w]<age[b+lru]) lru=w; } miss++; tag[b+lru]=line; age[b+lru]=t; } };
int main(int argc,char**argv){
  int LIMIT=atoi(argv[1]); int ANCH=atoi(argv[2]);
  long long N=0,blocks=0,base=0,visits=0,jumps=0,skipped=0,core=0,published=0,probes=0,cuts=0;
  long long jumpHist[6]={0}; Cache base2(1024,4), skip2(1024,4);
  for(int f=3;f<argc;++f){
    std::ifstream src(argv[f],std::ios::binary);
    std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
    Reader in{data,0};std::uint64_t window=0;
    while(in.bit+48<data.size()*8){
      window=((window<<1)|in.read(1))&0xffffffffffffULL;
      if(window!=0x314159265359ULL) continue;
      Column c; try { c=unpack(in); } catch(...) { break; }
      window=0;
      if(c.n<65536) continue;
      int n=c.n; std::vector<unsigned> inv(n); std::vector<unsigned char> sym(n); std::vector<char> keep(n,0);
      for(auto run:c.runs){ for(int i=0;i<run.len;++i){ inv[run.dest+i]=run.source+i; sym[run.source+i]=run.symbol; } if(run.len<=LIMIT) for(int i=0;i<run.len;++i) keep[run.source+i]=1; }
      keep[c.primary]=1;
      // text-order walk from primary: position 0 is row primary's text start? row primary has SA 0.
      std::vector<int> SA(n),order; std::vector<unsigned char> T(n); int row=c.primary;
      // psi walk: row_j after j+1 steps has SA j+1; T[j]=sym[row_j]. Row primary has SA 0.
      std::vector<int> rowAt(n); rowAt[0]=c.primary;
      for(int j=0;j<n;++j){ row=inv[row]; T[j]=sym[row]; SA[row]=(j+1)%n; if(j+1<n) rowAt[j+1]=row; }
      // F letter of row y = T[SA[y]]
      std::vector<int> rows; for(int y=0;y<n;++y) if(keep[y]) rows.push_back(y);
      int m=rows.size(); std::vector<int> rr(n,-1); for(int i=0;i<m;++i) rr[rows[i]]=i;
      // retained positions in text order
      std::vector<int> tpos; for(int p=0;p<n;++p) if(keep[rowAt[p]]) tpos.push_back(p);
      std::vector<int> succ(m),wpos(m),wlen(m);
      for(size_t k=0;k<tpos.size();++k){ int p=tpos[k], q=(k+1<tpos.size()?tpos[k+1]:n+tpos[0]); int i=rr[rowAt[p]]; succ[i]=rr[rowAt[q%n]]; wpos[i]=p; wlen[i]=q-p; }
      auto wordeq=[&](int a,int b){ if(wlen[a]!=wlen[b]) return false; for(int t=0;t<wlen[a];++t) if(T[(wpos[a]+t)%n]!=T[(wpos[b]+t)%n]) return false; return true; };
      // barriers: primary + anchors at evenly spaced text positions (first retained position at or after k*n/ANCH)
      std::vector<char> bar(m,0); bar[rr[c.primary]]=1;
      for(int a=1;a<ANCH;++a){ long long p0=(long long)a*n/ANCH; auto it=std::lower_bound(tpos.begin(),tpos.end(),(int)p0); if(it!=tpos.end()) bar[rr[rowAt[*it]]]=1; }
      std::vector<char> cut(m,0); for(int i=0;i<m;++i) cut[i]= (i+1==m)||bar[i+1]||!(succ[i+1]==succ[i]+1 && wordeq(i,i+1));
      base2.reset(); skip2.reset();
      for(size_t k=0;k<tpos.size();++k){ int i=rr[rowAt[tpos[k]]]; base2.touch(i>>4); }
      std::vector<char> probe(m,0); for(int i=0;i<m;++i){ if(cut[i]&&succ[i]+1<m) probe[succ[i]+1]=1; if(bar[i]&&i+1<m) probe[i+1]=1; }
      for(int i=0;i<m;++i) cuts+=cut[i];
      std::unordered_map<int,std::array<long long,4>> table;
      int x=rr[c.primary]; long long pos=0; bool haveRun=false; int rs=0; long long rp=0, rd=0;
      while(pos<n){
        if(bar[x]){ table.clear(); haveRun=true; rs=x; rp=pos; rd=0; }
        if(cut[x]&&haveRun){ if(rd>1&&pos-rp>=1){ table[rs+1]={rp,pos-rp,x+1,rd}; published++; } haveRun=false; }
        probes+=probe[x];
        auto it=table.find(x);
        if(it!=table.end()){ auto v=it->second; table.erase(it); if(v[0]+v[1]>pos||pos+v[1]>n){fprintf(stderr,"bad interval\n");return 1;} for(long long t=0;t<v[1];++t) if(T[v[0]+t]!=T[pos+t]){ fprintf(stderr,"copy mismatch\n"); return 1; } { int u=x; for(long long j=0;j<v[3];++j) u=succ[u]; if(u!=(int)v[2]){fprintf(stderr,"landing mismatch\n");return 1;} } pos+=v[1]; jumps++; core+=v[1]; skipped+=v[3];
          int b= v[3]<4?0: v[3]<16?1: v[3]<64?2: v[3]<256?3: v[3]<1024?4:5; jumpHist[b]+=v[3];
          x=(int)v[2]; haveRun=false; }
        else { skip2.touch(x>>4); int y=succ[x]; pos+=wlen[x]; visits++; if(cut[x]){ haveRun=true; rs=y; rp=pos; rd=0; } else if(haveRun) rd++; x=y; }
      }
      if(pos!=n) { fprintf(stderr,"pos mismatch\n"); return 1; }
      if(m!=0 && (long long)0==0){} 
      blocks++; N+=n; base+=m;
    }
  }
  printf("LIMIT %d anchors %d: blocks %lld n %lld | retained visits base %.4f n | walk visits %.4f n | jumps %.5f n | skipped visits %.4f n (%.1f%% of base) | copied bytes %.2f%% n | published %.5f n | probes %.4f n | cuts %.4f n\n",
    LIMIT,ANCH,blocks,N,(double)base/N,(double)visits/N,(double)jumps/N,(double)skipped/N,100.0*skipped/base,100.0*core/N,(double)published/N,(double)probes/N,(double)cuts/N);
  printf("  L2 model (edge array only, 256 KiB 4-way LRU, cold per block): baseline misses %.5f n (%.1f%% of visits); with skipping %.5f n; misses removed %.5f n = %.1f%% of baseline misses (visits removed %.1f%%)\n",(double)base2.miss/N,100.0*base2.miss/base,(double)skip2.miss/N,(double)(base2.miss-skip2.miss)/N,100.0*(base2.miss-skip2.miss)/base2.miss,100.0*skipped/base);
  const char* nm[]={"2-3","4-15","16-63","64-255","256-1023",">=1024"}; printf("  skipped visits by jump size (visits):"); for(int i=0;i<6;i++) printf(" %s %.1f%%",nm[i],100.0*jumpHist[i]/skipped); printf("\n");
}
