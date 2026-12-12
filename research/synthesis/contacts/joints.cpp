#include <queue>
// Lifetime and priority turn diagnostics. Supplied full clocks on the input
// to each join. No claim here about paying for their production.
#include "../diagonal/test.hpp"
#include <random>
#include <string>
#include <cmath>
using namespace diag;
struct Census {
    long items=0,segments=0,joins=0,turns=0,both=0,paid=0;
    void emit(std::string name,int p)const{
        std::cout<<name<<','<<p<<','<<items<<','<<segments<<','<<joins
          <<','<<turns<<','<<both<<','<<paid<<'\n';
    }
};
// In min Cartesian order take both exterior spines up to the new root,
// deleting common priorities. Count mandatory side changes among survivors.
void join(const int*gap,int l,int b,int r,Census&a) {
    assert(l<b && b<r);
    int last=gap[b];
    vector<int>x,y;
    for(int j=b-1;j>l;--j) if(gap[j]<last) {
        x.push_back(last=gap[j]);
    }
    last=gap[b];
    for(int j=b+1;j<r;++j) if(gap[j]<last) {
        y.push_back(last=gap[j]);
    }
    ++a.joins;a.paid+=x.size()+y.size();
    int prev=0;
    while(x.size()||y.size()){
        int u=x.empty()?INT32_MAX:x.back(),v=y.empty()?INT32_MAX:y.back();
        if(u<=v)x.pop_back();
        if(v<=u)y.pop_back();
        if(u==v){++a.both;continue;}
        int s=u<v?1:2;
        if(prev && s!=prev)++a.turns;
        prev=s;
    }
}
// One always-continuing column each round, otherwise immediate terminal.
// Uniform removal order. One group per test. Linked order stores the true
// remaining positions. Scan only through the first half of the removals.
void lifetimes(int n,std::mt19937&rng,Census&a){
    vector<int> death(n),ord(n),lo(n),hi(n),g(n);
    std::iota(death.begin(),death.end(),0);std::shuffle(death.begin(),death.end(),rng);
    for(int j=0;j<n;++j){ord[death[j]]=j;lo[j]=j-1;hi[j]=j+1;}
    a.items+=n;
    for(int t=0;t<n/2;++t){
        int b=ord[t],l=lo[b],r=hi[b];
        a.segments+=1+(l>=0)+(r<n);
        if(l>=0)hi[l]=r;
        if(r<n)lo[r]=l;
        if(l<0||r>=n)continue;
        int i=0,k=-1;
        for(int j=l;j>=0;j=lo[j]){++i;if(lo[j]>=0)g[i]=std::min(death[j],death[lo[j]]);}
        std::reverse(g.begin()+1,g.begin()+i);
        k=i;g[k]=std::min(death[l],death[r]);
        for(int j=r;j<n;j=hi[j]){++i;if(hi[j]<n)g[i]=std::min(death[j],death[hi[j]]);}
        assert(i==n-1-t);join(g.data(),0,k,i,a);
    }
}
// Efficient exact same turns for the test above. In suffix/prefix spine
// only record lows of future deletion times away from the newly joined
// pair matter. Query a segment tree for nearest survivor below threshold.
struct Alive {
    int base=1;
    vector<int> m;
    explicit Alive(const vector<int>&a) {
        while(base<int(a.size()))base*=2;
        m.assign(2*base,INT32_MAX);
        std::copy(a.begin(),a.end(),m.begin()+base);
        for(int i=base-1;i>0;--i)m[i]=std::min(m[i*2],m[i*2+1]);
    }
    void drop(int i){
        i+=base;m[i]=INT32_MAX;
        for(i/=2;i>0;i/=2)m[i]=std::min(m[i*2],m[i*2+1]);
    }
    int near(int i,int h,int bit)const{
        for(i+=base;i>1;i/=2)if((i&1)!=bit && m[i^1]<h){
            for(i^=1;i<base;){i=2*i+1-bit;if(m[i]>=h)i^=1;}
            return i-base;
        }
        return -1;
    }
};
void fast(int n,std::mt19937&rng,Census&a){
    vector<int> d(n),ord(n),x,y;
    std::iota(d.begin(),d.end(),0);std::shuffle(d.begin(),d.end(),rng);
    Alive z(d);for(int i=0;i<n;++i)ord[d[i]]=i;
    a.items+=n;
    for(int t=0;t<n/2;++t){
        int b=ord[t];z.drop(b);
        int l=z.near(b,n,0),r=z.near(b,n,1);
        a.segments+=1+(l>=0)+(r>=0);
        if(l<0||r<0)continue;
        ++a.joins;
        int h=std::min(d[l],d[r]),s=h;
        x.clear();y.clear();
        for(int j=l;(j=z.near(j,s,0))>=0;)x.push_back(s=d[j]);
        for(int j=r;(j=z.near(j,h,1))>=0;)y.push_back(h=d[j]);
        a.paid+=x.size()+y.size();int prev=0;
        while(!x.empty()||!y.empty()){
            int k=x.empty()||(!y.empty()&&y.back()<x.back())?2:1;
            if(prev && k!=prev)++a.turns;
            if(k==1)x.pop_back();else y.pop_back();
            prev=k;
        }
    }
}
// Construct actual last-column split lists under first-return to '"'
// or 32 steps. The child of c on [x,x+v) starts at LF(first c).
// A child which stops is not a decision list.
constexpr int Wmax=32;
struct Port { int j,h,n,dst;bool stop; };
struct Tot {
    Census a;
    long blocks=0,leaves=0,nodes=0,work=0,out=0,tall=0,pairs=0;
    long single=0,spill[7]{},regions[7]{},job[7]{};
    void emit(std::string name)const{
        a.emit(name,Wmax);
        std::cout<<"# blocks nodes ends visits positions capped side_arrivals new_contacts\n# "
        <<blocks<<' '<<nodes<<' '<<leaves<<' '<<work<<' '<<out<<' '
        <<tall<<' '<<single<<' '<<pairs<<'\n';
        std::cout<<"# cap regions entrants extra_jobs\n";
        for(int i=0;i<=6;++i)
            std::cout<<"# "<<(1<<i)<<' '<<regions[i]<<' '<<spill[i]<<' '<<job[i]<<'\n';
    }
};
struct Forest {
    struct Row {
        int start,n,d,p;
        vector<Port> out;
    };
    vector<Row> nodes;
    vector<int> lf;
    Bytes L;
    vector<int> end,depth;
    Tot& a;
    int build(int x,int n,int d,int parent){
        int id=nodes.size();
        nodes.push_back({x,n,d,parent,{}});++a.nodes;
        a.work+=n;
        std::array<int,256> req{},at{};
        Byte small[256];
        int k=0;
        for(int i=x;i<x+n;++i){
            assert(depth[i]==-1);depth[i]=d;
            int c=L[i];
            if(!req[c]){small[k++]=c;at[c]=i;}
            ++req[c];a.a.segments+=i==x||L[i]!=L[i-1];
        }
        for(int j=0;j<k;++j){
            int c=small[j],u=lf[at[c]],v=req[c];
            bool stop=c=='"'||d+1==Wmax;
            int y=-1;
            if(!stop)y=build(u,v,d+1,id);
            else {++a.leaves; a.tall+=c!='"'?v:0;}
            nodes[id].out.push_back({c,u,v,y,stop});
        }
        // On child lists gaps are indexed by the right member.
        // end[rank] is the first split time, or Wmax+1.
        std::array<int,256> base{},prev{};
        for(auto p:nodes[id].out){
            base[p.j]=p.h;prev[p.j]=p.h;
        }
        int first=x;
        for(int i=x;i<x+n;++i) {
            int c=L[i],j=lf[i];
            bool stop=c=='"'||d+1==Wmax;
            if(i!=x)end[i]=(L[i]!=L[i-1])?d:stop?Wmax+1:end[j];
            if(i==x||L[i]!=L[i-1])first=i;
            if(i+1==x+n||L[i+1]!=L[i]){
                int l=lf[first];
                assert(l==prev[c]);
                if(l>base[c]){
                    ++a.pairs;
                    if(!stop) join(end.data(),base[c],l,j+1,a.a);
                    else ++a.a.joins;
                }
                prev[c]=j+1;
            }
        }
        return id;
    }
    // Connected components with at most cap decision lists. Grow through
    // the child with largest actual arrival count, with preorder as tie.
    // Capped binary heap in the test, not included in the short-field bill.
    void cut(int bit,bool verify){
        using P=std::pair<int,int>;
        int cap=1<<bit;
        vector<int> root(nodes.size(),-1),loc(nodes.size());
        vector<vector<int>> by;
        for(int v=0;v<(int)nodes.size();++v){
            if(root[v]>=0)continue;
            ++a.regions[bit];
            a.spill[bit]+=nodes[v].n;
            a.job[bit]+=(nodes[v].n-1)/cap;
            std::priority_queue<P> q;
            q.emplace(nodes[v].n,-v);
            by.emplace_back();auto &z=by.back();
            while(!q.empty()&&(int)z.size()<cap){
                int u=-q.top().second;q.pop();
                loc[u]=z.size();z.push_back(u);root[u]=v;
                for(auto p:nodes[u].out)if(!p.stop)q.emplace(p.n,-p.dst);
            }
        }
        if(!verify)return;
        // Check the actual short fields and high-part recovery. This is a
        // scalar audit with full arrays in place of bit packing.
        vector<int> which(L.size()),rank(L.size()),count(nodes.size()),answer(L.size(),-1);
        vector<vector<int>> stops(nodes.size());
        vector<int> next(nodes.size()),done(nodes.size()),nxt(L.size(),-1);
        for(int u=(int)nodes.size()-1;u>=0;--u){
            auto&v=nodes[u];std::array<int,256> dst{};
            for(auto p:v.out)dst[p.j]=p.dst;
            for(int i=v.start;i<v.start+v.n;++i){
                int t=dst[L[i]],j=lf[i];
                if(t<0||root[t]!=root[u]){
                    rank[i]=int(stops[u].size())%cap;which[i]=loc[u];
                    stops[u].push_back(i);nxt[i]=t<0?-1:j;
                }else{rank[i]=rank[j];which[i]=which[j];}
            }
        }
        for(auto it=by.rbegin();it!=by.rend();++it){
            auto&z=*it;int v=z.front();
            for(int j=0;j<nodes[v].n;j+=cap){
                // checkpoint per stop class by propagation of one prefix
                // across retained children. Linear scan simulates rank.
                next[v]=j;
                for(int u:z){
                    auto &r=nodes[u];
                    std::array<int,256> keep{};
                    keep.fill(-1);
                    for(auto p:r.out)if(!p.stop&&root[p.dst]==v){
                        keep[p.j]=p.dst;
                    }
                    for(int i=r.start+done[u];i<r.start+next[u];++i){
                        int t=keep[L[i]];
                        if(t<0)++count[u];else ++next[t];
                    }
                    done[u]=next[u];
                }
                for(int h=j;h<std::min(nodes[v].n,j+cap);++h){
                    int i=nodes[v].start+h;
                    int u=z.at(which[i]);
                    int y=count[u];
                    int k=y+((rank[i]-y)&(cap-1));
                    int r=stops[u].at(k);
                    answer[i]=nxt[r]<0?lf[r]:answer[nxt[r]];
                    assert(answer[i]>=0);
                }
            }
        }
        for(int x=nodes[0].start;x<nodes[0].start+nodes[0].n;++x){
            int u=x;
            for(int d=0;d<Wmax;++d){
                int c=L[u];u=lf[u];if(c=='"')break;
            }
            assert(answer[x]==u);
        }
    }
    Forest(const Column&c,Tot&s,bool audit):lf(c.n),L(c.n),end(c.n,-1),depth(c.n,-1),a(s){
        int x=0,m=0;
        for(auto r:c.runs){
            if(r.symbol=='"')m+=r.len;else if(r.symbol<'"')x+=r.len;
            for(int i=0;i<r.len;++i){lf[r.source+i]=r.dest+i;L[r.source+i]=r.symbol;}
        }
        ++a.blocks;a.a.items+=m;a.out+=c.n;
        if(m==0)return;
        int first=build(x,m,0,-1);assert(first==0);
        for(auto&v:nodes){
            int big=0;for(auto p:v.out)if(!p.stop)big=std::max(big,p.n);
            for(auto p:v.out)if(!p.stop)a.single+=p.n;
            a.single-=big;
        }
        for(int b=0;b<=6;++b)cut(b,audit&&b==5);
    }
};
int main(int argc,char**argv){
    std::cout<<"input,p,items,runs,joins,turns,both,spine\n";
    std::mt19937 rng(876122);
    if(argc>1){
        Tot a{};
        for(int i=0;i<431;++i) {
            auto c=read(stem(argv[1],i));Forest test(c,a,argc>2);
        }
        a.emit("quoted");return 0;
    }
    for(int n=2;n<=512;++n) {
        Census a{},b{};auto tmp=rng;
        for(int j=0;j<3;++j){lifetimes(n,tmp,a);fast(n,rng,b);}
        assert(a.items==b.items && a.joins==b.joins && a.turns==b.turns &&
               a.paid==b.paid && a.both==0 && a.segments==b.segments);
    }
    for(int n=4;n<=(1<<20);n*=2){
        Census a{};
        for(int k=0;k<std::max(1,(1<<16)/n);++k)fast(n,rng,a);
        a.emit("random",n);
    }
}
