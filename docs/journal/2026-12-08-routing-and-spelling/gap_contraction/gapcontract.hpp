// C++ port of the gap-only contraction (selective_phi/phi_paths.py `paths`, counting only; no marks).
#include <vector>
#include <map>
#include <algorithm>
#include <set>
struct GStats { long long b=0,s=0,ties=0,strict=0,phases=0,units=0,r=0,completed=0; long long ph[8]={0}; long long phk[8]={0}; long long lw1=0, lport=0, lall=0; std::vector<int> cur; };
inline int pbin(long long k){ return k>=256?7:k>=64?6:k>=16?5:k>=8?4:k>=4?3:k>=2?2:1; }
struct Arr { long long w; bool start, stop; int pt=-1, nt=-1, pb=-1, nb=-1; bool inT=false,inB=false; };
struct DList {
  std::vector<Arr>& A; bool top; int head=-1, tail=-1;
  DList(std::vector<Arr>& a,bool t):A(a),top(t){}
  int& P(int i){return top?A[i].pt:A[i].pb;} int& N(int i){return top?A[i].nt:A[i].nb;} bool& In(int i){return top?A[i].inT:A[i].inB;}
  void push_back(int i){ P(i)=tail; N(i)=-1; if(tail>=0) N(tail)=i; else head=i; tail=i; In(i)=true; }
  void remove(int i){ int p=P(i),q=N(i); if(p>=0) N(p)=q; else head=q; if(q>=0) P(q)=p; else tail=p; In(i)=false; P(i)=N(i)=-1; }
  void insert_after(int at,int i){ int q=N(at); P(i)=at; N(i)=q; N(at)=i; if(q>=0) P(q)=i; else tail=i; In(i)=true; }
  void replace(int old,int i){ int p=P(old),q=N(old); P(i)=p; N(i)=q; if(p>=0) N(p)=i; else head=i; if(q>=0) P(q)=i; else tail=i; In(i)=true; In(old)=false; P(old)=N(old)=-1; }
};
// bands: (e = F start, h = row start, w)
inline GStats gap_contract(const std::vector<std::array<long long,3>>& bands){
  GStats st; st.r=bands.size();
  std::set<long long> H,E; for(auto&b:bands){H.insert(b[1]);E.insert(b[0]);}
  std::vector<Arr> A; std::vector<std::pair<long long,int>> dom,img;
  auto add=[&](long long d,long long i,long long w,bool start,bool stop){ int id=A.size(); A.push_back({w,start,stop}); if(d>=0) dom.push_back({d,id}); if(i>=0) img.push_back({i,id}); };
  for(auto&b:bands){ long long e=b[0],h=b[1],w=b[2]; bool hu=E.count(h), eu=H.count(e);
    if(w>1) add(e+1,h+1,w-1,false,false);
    if(!hu) add(-1,h,1,true,false);
    if(!eu) add(e,-1,1,false,true); }
  for(long long h:H) if(E.count(h)) st.units++;
  std::sort(dom.begin(),dom.end()); std::sort(img.begin(),img.end());
  DList top(A,true), bot(A,false);
  for(auto&p:dom) top.push_back(p.second); for(auto&p:img) bot.push_back(p.second);
  st.s=(long long)H.size()-st.units; st.b=(long long)dom.size()-(long long)H.size()+st.units;
  int prev=-2; long long run=0;
  while(top.tail>=0){
    int x=top.tail,y=bot.tail; long long a=A[x].w,d=A[y].w; int winner=-1;
    if(a>d){ A[x].w=a-d; A[y].w=d; A[y].stop=A[x].stop; bot.remove(y); bot.insert_after(x,y); winner=x; }
    else if(d>a){ A[y].w=d-a; A[x].w=a; A[x].start=A[y].start; top.remove(x); top.insert_after(y,x); winner=y; }
    else { st.ties++; top.remove(x); bot.remove(y);
      bool start=A[y].start, stop=A[x].stop;
      if(start&&stop){ st.completed++; }
      else if(!start){ // x replaces y in top; x keeps its bot position
        A[x].w=a; A[x].start=false; A[x].stop=stop; top.replace(y,x); }
      else { A[x].w=a; A[x].start=true; A[x].stop=false; } }
    if(winner>=0){ st.strict++; if(winner!=prev){ if(run){st.ph[pbin(run)]++; st.phk[pbin(run)]+=run; if(run>=16){ for(int v:st.cur){ st.lall++; if(v&1) st.lw1++; if(v&2) st.lport++; } }} st.cur.clear(); run=0; st.phases++; } run++; { long long lw = (winner==x)? d : a; bool port = (winner==x)? A[y].start : A[x].stop; st.cur.push_back((lw==1) | (port?2:0)); } }
    else { if(run){st.ph[pbin(run)]++; st.phk[pbin(run)]+=run; if(run>=16){ for(int v:st.cur){ st.lall++; if(v&1) st.lw1++; if(v&2) st.lport++; } }} st.cur.clear(); run=0; }
    prev=winner<0?-2:winner;
  }
  if(run){st.ph[pbin(run)]++; st.phk[pbin(run)]+=run;}
  return st;
}
