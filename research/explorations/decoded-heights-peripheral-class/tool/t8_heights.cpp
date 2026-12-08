// T8 decoded heights: per-block peripheral decomposition and Rauzy height tracking.
// Includes the 16:52Z bundle's unmodified peripheral.cpp (its main renamed by macro).
#define main peripheral_main
#include PERIPHERAL_CPP
#undef main
#include <map>
#include <cmath>

struct Lists { std::vector<int> prv, nxt; int head=-1, tail=-1;
  void init(const std::vector<int>& order,int d){prv.assign(d,-1);nxt.assign(d,-1);
    for(size_t k=0;k<order.size();++k){int x=order[k];prv[x]=k?order[k-1]:-1;nxt[x]=k+1<order.size()?order[k+1]:-1;}
    head=order.front();tail=order.back();}
  void unlink(int x){ if(prv[x]>=0)nxt[prv[x]]=nxt[x]; else head=nxt[x]; if(nxt[x]>=0)prv[nxt[x]]=prv[x]; else tail=prv[x]; prv[x]=nxt[x]=-1;}
  void insert_after(int x,int a){ prv[x]=a; nxt[x]=nxt[a]; if(nxt[a]>=0)prv[nxt[a]]=x; else tail=x; nxt[a]=x;}
  void replace(int old,int x){ prv[x]=prv[old]; nxt[x]=nxt[old]; if(prv[old]>=0)nxt[prv[old]]=x; else head=x; if(nxt[old]>=0)prv[nxt[old]]=x; else tail=x; prv[old]=nxt[old]=-1;}
};

int main(int argc,char** argv){
  constexpr std::uint64_t magic=0x314159265359ULL,mask=(1ULL<<48)-1;
  for(int file=1;file<argc;++file){
    std::ifstream stream(argv[file],std::ios::binary); if(!stream) return 2;
    std::vector<Byte> bytes((std::istreambuf_iterator<char>(stream)),{});
    Reader in{bytes,0}; int nwhole=0; std::uint64_t window=0;
    try{ while(in.bit<bytes.size()*8){
      window=((window<<1)|in.read(1))&mask; if(window!=magic)continue;
      auto col=unpack(in);
      if(col.n>500000){
        MoveIndex ix(col); auto ev=acquire(ix); verify(col,ev);
        const int r=col.runs.size();
        std::vector<int> cnt(r,0), w(r,0); std::map<int,long long> count_rows_by_value; // all count values incl. 1
        for(auto [row,c]: ev.count_edges){ count_rows_by_value[c]++;
          auto it=std::prev(std::upper_bound(col.runs.begin(),col.runs.end(),row,[](int x,const Run& run){return x<run.source;}));
          int i=it-col.runs.begin(); if(it->symbol!=c) throw std::runtime_error("symbol"); ++cnt[i]; }
        for(int i=0;i<r;++i) if(cnt[i]){ if(cnt[i]!=col.runs[i].len) throw std::runtime_error("mixed run"); w[i]=col.runs[i].symbol-1; }
        // endpoint classes (same construction as peripheral.cpp)
        std::vector<int> bottom={0}; for(auto i:ix.dest_ids)bottom.push_back(i+1); bottom.push_back(r+1);
        std::vector<int> tau(r+1),label(r+1,-1); for(int j=0;j<=r;++j)tau[bottom[j]]=bottom[j+1]-1;
        std::vector<long long> orders;
        for(int j=0;j<=r;++j) if(label[j]<0){int id=orders.size(),v=j,ord=-1; do{label[v]=id;ord+=0<v&&v<r;v=tau[v];}while(v!=j); orders.push_back(ord);}
        const int K=orders.size();
        auto bnd=[&](auto pred){ std::vector<long long> b(K,0); for(int i=0;i<r;++i){long long x=pred(i); if(x){b[label[i]]-=x;b[label[i+1]]+=x;}} return b; };
        auto dw=bnd([&](int i){return (long long)w[i];});
        auto dt=bnd([&](int){return 1LL;});
        // per count symbol: boundary of its count runs (unweighted) and of its whole letter column
        std::map<int,std::vector<long long>> d_countruns, d_column; std::map<int,int> runs_count, runs_literal; std::map<int,long long> rows_literal;
        std::map<int,int> straddle;
        for(auto& [c,_]:count_rows_by_value){
          d_countruns[c]=bnd([&](int i){return (long long)(cnt[i]&&col.runs[i].symbol==c);});
          d_column[c]=bnd([&](int i){return (long long)(col.runs[i].symbol==c);});
          for(int i=0;i<r;++i) if(col.runs[i].symbol==c){ if(cnt[i]){runs_count[c]++; if(label[i]!=label[i+1])straddle[c]++;} else {runs_literal[c]++;rows_literal[c]+=col.runs[i].len;} }
        }
        // bucket joins: class of the bottom cut before each occurring letter's F bucket, and after the last
        std::string joins="[";
        { int j=0; bool f=true; while(j<r){ int c=col.runs[ix.dest_ids[j]].symbol; int start=j; while(j<r && col.runs[ix.dest_ids[j]].symbol==c) ++j;
            int cls_start = label[ix.dest_ids[start]]; int cls_end = label[ix.dest_ids[j-1]+1];
            if(start>0 && label[ix.dest_ids[start-1]+1]!=cls_start) throw std::runtime_error("join identification");
            joins += std::string(f?"":",") + "[" + std::to_string(c) + "," + std::to_string(cls_start) + "," + std::to_string(cls_end) + "]"; f=false; }
          if(label[0]!=label[ix.dest_ids[0]] || label[r]!=label[ix.dest_ids[r-1]+1]) throw std::runtime_error("domain ends"); }
        joins += "]";
        long long wsum=0; for(int i=0;i<r;++i) wsum+=(long long)w[i]*col.runs[i].len;
        // Rel (peripheral) component: dw modulo span(dt)
        int l0=label[0], lr=label[r]; long long lam = (l0!=lr)? dw[lr] : 0;
        std::vector<long long> rel(K); long long rel_l1=0; for(int k=0;k<K;++k){rel[k]=dw[k]-lam*dt[k]; rel_l1+=std::llabs(rel[k]);}
        // run-length structure
        int maxlen=0; long long rows_ge4=0; for(auto& run:col.runs){maxlen=std::max(maxlen,run.len); if(run.len>=4)rows_ge4+=run.len;}
        // ---- Rauzy induction with heights P^T 1 and P^T w (P^T e = P^T 1 + P^T w) ----
        std::vector<long long> len(r),H1(r,1),Hw(r); for(int i=0;i<r;++i){len[i]=col.runs[i].len;Hw[i]=w[i];}
        std::vector<int> top(r); std::iota(top.begin(),top.end(),0);
        Lists T,B; T.init(top,r); B.init(ix.dest_ids,r);
        std::vector<char> alive(r,1); int d=r; long long steps=0, ties=0, total=col.n;
        const double mu=double(wsum)/col.n;
        std::string ck="["; int next_ck=r/2; bool first=true;
        auto checkpoint=[&](const char* tag){
          long long s1=0,se=0; double maxdev=0,ldev=0; long long zero=0; double maxrel=0;
          for(int x=0;x<r;++x) if(alive[x]){ s1+=len[x]*H1[x]; se+=len[x]*Hw[x];
            double dev=Hw[x]-mu*H1[x]; maxdev=std::max(maxdev,std::fabs(dev)); ldev+=len[x]*std::fabs(dev); zero+=(Hw[x]==0); maxrel=std::max(maxrel,std::fabs(dev)/H1[x]); }
          if(s1!=col.n||se!=wsum) throw std::runtime_error("tower tiling");
          char buf[400]; snprintf(buf,sizeof buf,"%s{\"tag\":\"%s\",\"d\":%d,\"steps\":%lld,\"ties\":%lld,\"total\":%lld,\"max_abs_dev\":%.3f,\"mean_abs_dev_rows\":%.5f,\"max_rel_dev\":%.6f,\"towers_w0\":%lld}",first?"":",",tag,d,steps,ties,total,maxdev,ldev/total,maxrel,zero);
          ck+=buf; first=false; };
        checkpoint("start");
        while(d>1){
          int A=T.tail, Bb=B.tail; if(A==Bb) throw std::runtime_error("fixed band before d=1");
          if(len[A]>len[Bb]){ len[A]-=len[Bb]; total-=len[Bb]; H1[Bb]+=H1[A]; Hw[Bb]+=Hw[A]; B.unlink(Bb); B.insert_after(Bb,A); }
          else if(len[Bb]>len[A]){ len[Bb]-=len[A]; total-=len[A]; H1[A]+=H1[Bb]; Hw[A]+=Hw[Bb]; T.unlink(A); T.insert_after(A,Bb); }
          else { total-=len[A]; H1[Bb]+=H1[A]; Hw[Bb]+=Hw[A]; T.unlink(A); B.unlink(Bb); B.replace(A,Bb); alive[A]=0; --d; ++ties; }
          ++steps;
          if(d<=next_ck && d>1){ checkpoint("d<=r/2^k"); next_ck=d/2; }
        }
        checkpoint("end");
        ck+="]";
        // ---- emit ----
        auto vec=[](const std::vector<long long>& v){std::string s="[";for(size_t i=0;i<v.size();++i){s+=(i?",":"")+std::to_string(v[i]);}return s+"]";};
        std::cout<<"{\"window\":\""<<argv[file]<<"\",\"block\":"<<nwhole<<",\"n\":"<<col.n<<",\"r\":"<<r<<",\"kappa\":"<<K
          <<",\"l0\":"<<l0<<",\"lr\":"<<lr<<",\"orders\":"<<vec(orders)<<",\"dw\":"<<vec(dw)<<",\"dt\":"<<vec(dt)<<",\"rel\":"<<vec(rel)<<",\"rel_l1\":"<<rel_l1
          <<",\"w_sum\":"<<wsum<<",\"max_run\":"<<maxlen<<",\"rows_in_runs_ge4\":"<<rows_ge4<<",\"letter_joins\":"<<joins<<",\"symbols\":{";
        bool f=true; for(auto& [c,nr]:count_rows_by_value){ std::cout<<(f?"":",")<<"\""<<c<<"\":{\"count_rows\":"<<nr<<",\"count_runs\":"<<runs_count[c]<<",\"straddling_count_runs\":"<<straddle[c]
          <<",\"literal_runs\":"<<runs_literal[c]<<",\"literal_rows\":"<<rows_literal[c]<<",\"d_countruns\":"<<vec(d_countruns[c])<<",\"d_column\":"<<vec(d_column[c])<<"}"; f=false; }
        std::cout<<"},\"induction\":"<<ck<<"}\n";
      }
      ++nwhole; window=0; } }catch(Incomplete&){}
  }
}
