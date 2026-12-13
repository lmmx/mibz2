// Research-only oracle graph and trace; no production decoder code.
#include "bzip_column.hpp"
#include <numeric>
#include <map>
#include <random>
#include <cstring>
#include <sstream>

struct Stack {
    std::vector<int> bit, last; int time=0, distinct=0;
    Stack(int events,int lines):bit(events+3),last(lines,-1){}
    void add(int p,int d){for(++p;p<(int)bit.size();p+=p&-p)bit[p]+=d;}
    int sum(int p)const{int s=0;for(++p;p>0;p-=p&-p)s+=bit[p];return s;}
    int distance(int line)const{return last[line]<0?-1:distinct-sum(last[line]);}
    int touch(int line){int d=distance(line);if(last[line]>=0)add(last[line],-1);else ++distinct;last[line]=time;add(time++,1);return d;}
};
struct SetCache {
 std::array<std::array<int,4>,1024> sets;
 SetCache(){for(auto &s:sets)s.fill(-1);}
 bool miss(int line)const{const auto&s=sets[line%1024];return std::find(s.begin(),s.end(),line)==s.end();}
 bool touch(int line){auto&s=sets[line%1024];auto it=std::find(s.begin(),s.end(),line);bool absent=it==s.end();int pos=absent?3:int(it-s.begin());for(int j=pos;j>0;--j)s[j]=s[j-1];s[0]=line;return absent;}
};
int bucket(int d){return d<0?0:d<256?1:d<4096?2:3;}
struct Graph {
 int n,m,mark; std::vector<int> succ,len,pos; std::vector<Byte> text;
 Graph()=default;
 Graph(const Column& c,int limit){
  n=c.n;std::vector<int> inv(n),rowAt(n),rank(n,-1);std::vector<Byte> sym(n),keep(n);
  for(auto r:c.runs){for(int i=0;i<r.len;++i){inv[r.dest+i]=r.source+i;sym[r.source+i]=r.symbol;}if(r.len<=limit)for(int i=0;i<r.len;++i)keep[r.source+i]=1;}
  keep[c.primary]=1;int row=c.primary;rowAt[0]=row;text.resize(n);
  for(int j=0;j<n;++j){row=inv[row];text[j]=sym[row];if(j+1<n)rowAt[j+1]=row;}
  // This oracle deliberately covers one primitive cycle, matching the original census.
  std::vector<char> seen(n);for(int r:rowAt){if(seen[r])throw std::runtime_error("nonprimitive cycle");seen[r]=1;}
  m=0;for(int r=0;r<n;++r)if(keep[r])rank[r]=m++;
  mark=rank[c.primary];succ.resize(m);len.resize(m);pos.resize(m);std::vector<int> tp;
  for(int p=0;p<n;++p)if(keep[rowAt[p]])tp.push_back(p);
  for(int j=0;j<(int)tp.size();++j){int p=tp[j],q=j+1<(int)tp.size()?tp[j+1]:n;int r=rank[rowAt[p]];succ[r]=rank[rowAt[q%n]];len[r]=q-p;pos[r]=p;}
 }
 bool equal(int a,int b)const{if(len[a]!=len[b])return false;for(int t=0;t<len[a];++t)if(text[(pos[a]+t)%n]!=text[(pos[b]+t)%n])return false;return true;}
};
struct Counts {
 long long visits=0,skipped=0,jumps=0,bytes=0,pubs=0,probes=0,broad=0,boundary=0;
 long long actual[4]={}, selected[2][4]={}, issue[2][4]={}, all[2][4]={};
 long long control_refs=0,control_misses=0,control_set_misses=0;
 long long set_misses=0,selected_set[2]={},issue_set[2]={};
 long long pair_boundary[2]={}, selected_boundary[2]={}, jump_type[2]={};
};
struct Trace {Counts c;std::vector<int> distance,selected,donor,set_miss;};
struct Job{int source,dest,bytes;};
struct Cert{int source,steps,bytes,landing,seg;};
struct Lane{int x,seg,left,rs=0,rd=0,rb=0;bool have=true;};
Trace simulate(const Graph& g,int mode,int alignment,int anchorsCount=16,int laneCount=4,const Trace* base=nullptr,bool sourceControl=false,std::vector<std::pair<char,int>>* events=nullptr){
 const int m=g.m, ac=std::min(m,anchorsCount),lc=std::min(ac,laneCount);
 std::vector<int> anchors(ac),bar(m,-1),seg(m),remaining(m);for(int k=0;k<ac;++k){anchors[k]=(g.mark+(long long)k*m/ac)%m;bar[anchors[k]]=k;}
 for(int k=0;k<ac;++k){std::vector<int> path;int x=anchors[k];do{seg[x]=k;path.push_back(x);x=g.succ[x];}while(bar[x]<0);for(int i=0;i<(int)path.size();++i)remaining[path[i]]=path.size()-i;}
 std::vector<char> cut(m),probe(m);for(int x=0;x<m;++x)cut[x]=x+1==m||bar[x+1]>=0||!(g.succ[x+1]==g.succ[x]+1&&g.equal(x,x+1));
 for(int x=0;x<m;++x){if(cut[x]&&g.succ[x]+1<m)probe[g.succ[x]+1]=1;if(bar[x]>=0&&x+1<m)probe[x+1]=1;}
 // Real addresses, controlled modulo-64 alignment, 4-byte packed forward edges.
 std::vector<uint32_t> allocation(m+32);uintptr_t raw=(uintptr_t)allocation.data();int padding=((64-raw%64)%64)/4;uint32_t* edges=allocation.data()+padding+alignment;
 for(int x=0;x<m;++x)edges[x]=g.succ[x];
 uintptr_t first=(uintptr_t)edges/64;
 auto line=[&](int x){return int((uintptr_t)(edges+x)/64-first);};
 Stack stack(m+512,line(m-1)+1);SetCache cache;std::map<int,Cert> table;std::vector<char> walked(m),done(m);
 std::vector<Byte> output(g.n,255);std::vector<Job> jobs;
 Trace r;r.distance.assign(m,-2);r.selected.assign(m,0);r.donor.assign(m,-1);r.set_miss.assign(m,0);
 std::vector<Lane> lanes;int next=0,total=0;
 auto prepare=[&](Lane &l){int x=l.x;if(done[x])throw std::runtime_error("double visit");
   if(cut[x]&&l.have){if(l.rd>1){table[l.rs+1]=Cert{l.rs,l.rd,l.rb,x+1,l.seg};++r.c.pubs;}l.have=false;}
   ++r.c.probes;r.c.broad+=probe[x];auto it=table.find(x);
   bool jump=mode&&it!=table.end()&&(mode==2||it->second.seg==l.seg)&&it->second.steps<=l.left;
   if(jump){Cert c=it->second;table.erase(it);int u=x,s=c.source,bytes=0,t=c.seg==l.seg?0:1;
    jobs.push_back(Job{g.pos[c.source],g.pos[x],c.bytes});
    ++r.c.jumps;++r.c.jump_type[t];r.c.bytes+=c.bytes;r.c.skipped+=c.steps;
    for(int j=0;j<c.steps;++j){if(done[u]||!walked[s]||u!=s+1||!g.equal(u,s)||seg[u]!=l.seg)throw std::runtime_error("invalid copy");
     done[u]=1;r.selected[u]=1;r.donor[u]=c.seg;++r.c.issue[t][bucket(stack.distance(line(u)))];
     if(base){++r.c.selected[t][bucket(base->distance[u])];r.c.selected_set[t]+=base->set_miss[u];}
     r.c.issue_set[t]+=cache.miss(line(u));
     if(line(u)!=line(s))++r.c.selected_boundary[t];
     bytes+=g.len[u];u=g.succ[u];s=g.succ[s];}
    if(u!=c.landing||bytes!=c.bytes)throw std::runtime_error("invalid landing/length");
    l.x=u;l.left-=c.steps;l.have=false;total+=c.steps;

   }
   return jump;
 };
 auto emit=[&](Lane &l,int d,int setMiss){int x=l.x;if(events)events->emplace_back('e',x);

    std::copy_n(g.text.begin()+g.pos[x],g.len[x],output.begin()+g.pos[x]);
    r.set_miss[x]=setMiss;r.c.set_misses+=setMiss;r.distance[x]=d;++r.c.actual[bucket(d)];++r.c.visits;walked[x]=done[x]=1;++total;
    if(x>0){int t=seg[x]==seg[x-1]?0:1;++r.c.all[t][bucket(d)];if(line(x)!=line(x-1))++r.c.pair_boundary[t];}
    int y=edges[x];if(cut[x]){l.have=true;l.rs=y;l.rd=l.rb=0;}else if(l.have){++l.rd;l.rb+=g.len[x];}l.x=y;--l.left;
 };
 auto demand=[&](Lane &l){int x=l.x;if(events)events->emplace_back('r',x);int d=stack.touch(line(x));int miss=cache.touch(line(x));emit(l,d,miss);};
 // Save pre-touch distance: querying after touch would erase capacity misses.
 auto touchControl=[&](int x){if(events)events->emplace_back('r',x);int d=stack.touch(line(x));++r.c.control_refs;r.c.control_misses+=d<0||d>=4096;r.c.control_set_misses+=cache.touch(line(x));};
 auto start=[&](Lane &l){while(next<ac){int k=next++,x=anchors[k];l=Lane{x,k,remaining[x],x,0,0,true};if(!sourceControl)return true;if(prepare(l))throw std::runtime_error("unexpected anchor jump");demand(l);touchControl(l.x);if(l.left)return true;}return false;};
 if(sourceControl)for(int x:anchors)touchControl(x);
 for(int k=0;k<lc;++k){Lane l{};if(start(l))lanes.push_back(l);}
 while(!lanes.empty()){
  if(sourceControl){
   bool hit=false;
   if(m-total<(int)lanes.size()){for(auto &l:lanes){touchControl(l.x);if(!l.left){hit=true;break;}}if(!hit)throw std::runtime_error("short budget without anchor");}
   else {for(auto &l:lanes)hit|=!l.left;if(hit)for(auto &l:lanes)touchControl(l.x);}
   if(hit){for(int i=0;i<(int)lanes.size();){touchControl(lanes[i].x);if(!lanes[i].left&&!start(lanes[i])){lanes[i]=lanes.back();lanes.pop_back();continue;}++i;}continue;}
   std::vector<int> d(lanes.size()),miss(lanes.size());std::vector<bool> jumped(lanes.size());
   for(int i=0;i<(int)lanes.size();++i)jumped[i]=prepare(lanes[i]);
   for(int i=0;i<(int)lanes.size();++i)if(!jumped[i]){if(events)events->emplace_back('r',lanes[i].x);d[i]=stack.touch(line(lanes[i].x));miss[i]=cache.touch(line(lanes[i].x));}
   for(int i=0;i<(int)lanes.size();++i)if(!jumped[i])emit(lanes[i],d[i],miss[i]);
  }else{
   for(auto &l:lanes)if(!prepare(l))demand(l);
   for(int i=0;i<(int)lanes.size();){if(lanes[i].left==0){if(start(lanes[i]))++i;else{lanes[i]=lanes.back();lanes.pop_back();}}else ++i;}
  }
 }
 if(sourceControl)for(int x:anchors)touchControl(x);
 if(total!=m||r.c.visits+r.c.skipped!=m)throw std::runtime_error("incomplete graph");
 for(bool reverse:{false,true}){auto repaired=output;for(int j=0;j<(int)jobs.size();++j){auto c=jobs[reverse?jobs.size()-1-j:j];if(c.source+c.bytes>g.n||c.dest+c.bytes>g.n)throw std::runtime_error("copy crosses primary");std::copy_n(repaired.begin()+c.source,c.bytes,repaired.begin()+c.dest);}if(repaired!=g.text)throw std::runtime_error("deferred output mismatch");}
 return r;
}
void print(const std::string& file,int block,const Graph& g,int a,int mode,const Counts& c){
 std::cout<<file<<','<<block<<','<<g.n<<','<<g.m<<','<<a*4<<','<<mode<<','<<c.visits<<','<<c.skipped<<','<<c.jumps<<','<<c.bytes<<','<<c.pubs<<','<<c.probes<<','<<c.broad;
 for(auto v:c.actual)std::cout<<','<<v;
 for(auto &h:c.all)for(auto v:h)std::cout<<','<<v;
 for(auto &h:c.selected)for(auto v:h)std::cout<<','<<v;
 for(auto &h:c.issue)for(auto v:h)std::cout<<','<<v;
 for(auto v:c.pair_boundary)std::cout<<','<<v;
 for(auto v:c.selected_boundary)std::cout<<','<<v;
 for(auto v:c.jump_type)std::cout<<','<<v;
 std::cout<<','<<c.control_refs<<','<<c.control_misses<<','<<c.control_set_misses;
 std::cout<<','<<c.set_misses;for(auto v:c.selected_set)std::cout<<','<<v;for(auto v:c.issue_set)std::cout<<','<<v;
 std::cout<<'\n';
}
int main(int argc,char**argv){try{
 if(argc<3){std::cerr<<"usage: census alignment_u32[0..15] windows...\n";return 2;}
 int a=std::stoi(argv[1]);if(a<0||a>15)throw std::runtime_error("alignment out of range");
 std::cout<<"file,block,n,m,alignment,mode,visits,skipped,jumps,bytes,publications,table_probes,broad_hits";
 for(auto group:{"actual","all_same","all_cross","selected_same","selected_cross","issue_same","issue_cross"})for(auto b:{"cold","near256","near4096","far4096"})std::cout<<','<<group<<'_'<<b;
 std::cout<<",all_boundary_same,all_boundary_cross,selected_boundary_same,selected_boundary_cross,jumps_same,jumps_cross,control_refs,control_misses,control_set_misses,set_misses,selected_set_same,selected_set_cross,issue_set_same,issue_set_cross\n";
 bool sourceControl=std::string(argv[2])=="--source-control";
 for(int f=sourceControl?3:2;f<argc;++f){std::ifstream src(argv[f],std::ios::binary);if(!src)throw std::runtime_error("missing input");std::vector<Byte> data((std::istreambuf_iterator<char>(src)),{});Reader in{data,0};uint64_t window=0;int block=0;
  while(in.bit+48<data.size()*8){window=((window<<1)|in.read(1))&0xffffffffffffULL;if(window!=0x314159265359ULL)continue;Column c;try{c=unpack(in);}catch(const Incomplete&){break;}window=0;if(c.n<65536)continue;Graph g(c,16);auto base=simulate(g,0,a,16,4,nullptr,sourceControl);print(argv[f],block,g,a,0,base.c);for(int mode:{1,2}){auto r=simulate(g,mode,a,16,4,&base,sourceControl);print(argv[f],block,g,a,mode,r.c);}++block;}
 }
 }catch(const std::exception& e){std::cerr<<e.what()<<'\n';return 1;}return 0;
}
