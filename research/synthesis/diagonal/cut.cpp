#include "test.hpp"
#include <queue>
#include <map>
using namespace diag;
struct Flow {
    struct Edge {int v,w;};
    vector<vector<int>> g;
    vector<Edge> es;
    vector<int> level,next;
    int s,t;
    explicit Flow(int n):g(n+2),level(n+2),next(n+2),s(n),t(n+1){}
    void arc(int u,int v,int w){
        if(!w || u==v) return;
        g[u].push_back(es.size());es.push_back({v,w});
        g[v].push_back(es.size());es.push_back({u,0});
    }
    bool bfs(){
        std::fill(level.begin(),level.end(),-1);
        std::queue<int> q; q.push(s);level[s]=0;
        while(!q.empty()){
            int u=q.front();q.pop();
            for(int i:g[u]){
                auto e=es[i];
                if(e.w && level[e.v]<0) {level[e.v]=level[u]+1;q.push(e.v);}
            }
        }
        return level[t]>=0;
    }
    int send(int u,int w){
        if(u==t) return w;
        for(int& k=next[u];k<int(g[u].size());++k){
            int i=g[u][k];
            auto& e=es[i];
            if(e.w && level[e.v]==level[u]+1){
                int z=send(e.v,std::min(w,e.w));
                if(z){e.w-=z;es[i^1].w+=z;return z;}
            }
        }
        return 0;
    }
    int solve(){
        int h=0;
        while(bfs()){
            std::fill(next.begin(),next.end(),0);
            while(int z=send(s,100000000)) h+=z;
        }
        return h;
    }
};
struct Border {int i,j,w;};
struct Price {
    int s=0,t=0,p=0;
    int val(int g)const{return s+16*t+g*p;}
    Price& operator+=(Price q){s+=q.s;t+=q.t;p+=q.p;return *this;}
};
void analyse(const Column& c,int block) {
    const auto& r=c.runs;
    int n=int(r.size());
    vector<Border> edges;
    vector<int> ord(n);
    std::iota(ord.begin(),ord.end(),0);
    std::sort(ord.begin(),ord.end(),[&](int i,int j){return r[i].dest<r[j].dest;});
    int j=0;
    std::map<int,Price> events;
    for(int i=0;i<n;++i){
        int y=r[i].source+r[i].len;
        events[r[i].len]+={r[i].len,-1,0};
        for(int x=r[i].source;x<y;){
            int v=ord[j],h=r[v].dest+r[v].len;
            int w=std::min(h,y)-x;
            edges.push_back({i,v,w});
            if(r[i].len>r[v].len){events[r[v].len].p+=w;events[r[i].len].p-=w;}
            x+=w;
            if(x==h) ++j;
        }
    }
    for(int g:{1,4,16}){
        Price cur{0,n,0},best=cur;
        int limit=0;
        for(auto [w,d]:events){cur+=d;if(cur.val(g)<best.val(g)){best=cur;limit=w;}}
        assert(cur.s==c.n && !cur.t && !cur.p);
        auto price=[&](auto islong){
            Price q;
            for(int i=0;i<n;++i) if(islong(i)) ++q.t;else q.s+=r[i].len;
            for(auto e:edges) if(islong(e.i) && !islong(e.j)) q.p+=e.w;
            return q;
        };
        // Source side = long. Remove the common unary cost before max-flow.
        Flow f(n); int fixed=0;
        for(int i=0;i<n;++i){
            int w=r[i].len;
            fixed+=std::min(w,16);
            if(w>16) f.arc(f.s,i,w-16);
            if(w<16) f.arc(i,f.t,16-w);
        }
        for(auto e:edges) f.arc(e.i,e.j,g*e.w);
        int val=fixed+f.solve();
        Price opt=price([&](int i){return f.level[i]>=0;});
        assert(opt.val(g)==val && val<=best.val(g));
        assert(price([&](int i){return r[i].len>limit;}).val(g)==best.val(g));
        if(block<0){
            int a=16*n,b=16*n;
            for(int i=0;i<(1<<n);++i)
                a=std::min(a,price([&](int j){return (i>>j)&1;}).val(g));
            for(int k=0;k<=c.n;++k)
                b=std::min(b,price([&](int j){return r[j].len>k;}).val(g));
            assert(val==a && b==best.val(g));
        } else std::cout<<block<<','<<g<<','<<n<<','<<edges.size()<<','<<limit<<','<<best.s<<','<<best.t<<','<<best.p<<','<<best.val(g)<<','<<opt.s<<','<<opt.t<<','<<opt.p<<','<<val<<'\n';
    }
}
int main(int argc,char** argv){
    for(int a=0;a<1024;++a){
        Bytes l;
        for(int j=0;j<10;++j) l.insert(l.end(),1+((a+19*j)%32),(a>>j)&1);
        analyse(from(l,0),-1);
    }
    std::cout<<"block,g,r,edges,limit,hs,ht,hp,threshold,s,t,p,opt\n";
    for(int i=0;i<431 && argc==2;++i) {
        Column c=read(stem(argv[1],i));
        if(c.n>=65536) analyse(c,i);
    }
    return 0;
}
