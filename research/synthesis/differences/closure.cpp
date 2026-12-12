// Diagnostic only. Visits the massive *supplied* reference coordinates to
// audit witness ranks, then computes whole-copy closure on output intervals.
#include "../diagonal/test.hpp"
#include "recipe.hpp"
#include <queue>
using namespace crossing;
struct Interval {int lo,end,src;};
struct Geometry {
    long long cnt=0,sum=0,multi=0,slack=0,transitions=0;
    int m=0;
    void audit(const Column& c, const Plan& plan,const Segments& g,const vector<Item>& a) {
        Dense d(c);
        vector<int> hf(c.n),head,sl(c.n),length(c.n,1);
        for(auto t:g.r){
            assert(t.head==int(head.size()));head.push_back(t.l);
            for(int j=0;j<t.w;j++) sl[t.f+j]=j;
        }
        for(auto t:plan.edits)length[t.row]=t.copies;
        int y=c.primary,total=0;
        for(int i=0;i<c.n;++i,y=d.psi[y]){hf[y]=total;total+=length[y];}
        assert(y==c.primary&&total==plan.output);
        for(int j=0;j<int(a.size());j++) {
            auto t=a[j];int v=head[j];
            assert(t.offset==hf[v]);
            if(!t.width)continue;
            int b=c.n,x=v,k=0,mu=0;
            for(int i=0;i<t.width;++i,x=d.psi[x]){
                if(sl[x]<b){k=i;b=sl[x];mu=1;}
                else mu+=sl[x]==b;
            }
            assert(b>0&&b<=v&&-t.add==k+1&&sl[x]==0&&d.psi[x]==head[t.next]);
            assert(hf[v-b]==a[t.donor].offset+t.add);
            for(int i=0;i<t.width;++i,v=d.psi[v]) {
                int u=v-b;
                assert(length[u]==1&&d.f[u]==d.f[v]&&d.psi[v]==d.psi[u]+b);
                if(i==k)assert(d.psi[u]==head[t.donor]);
                assert((sl[v]==b)==(sl[u]==0));
            }
            ++cnt;sum+=mu;multi+=mu>1;slack+=b;
            transitions+=t.width;m=std::max(m,b);
        }
    }
};
struct Edge {int dst,prev;};
void test(int block, const vector<Item>& a,int first,int K,bool sides) {
    vector<Interval> q;
    int byte=0;
    int i=first;
    do {
        auto t=a[i];i=t.next;
        if(t.width<=(sides?2*K:K))continue;
        int b=sides?K:0;
        q.push_back({t.offset+b,t.offset+t.width-b,a[t.donor].offset+t.add+b});
        byte+=t.width-2*b;
    }while(i!=first);
    int n=q.size(),self=0;
    vector<int> start(n,-1),deg(n),ready,level(n,1);
    vector<Edge> adj;
    for(int j=0;j<n;++j){
        auto x=q[j];
        auto it=std::lower_bound(q.begin(),q.end(),x.src,[](auto l,int v){return l.end<=v;});
        for(;it!=q.end()&&it->lo<x.src+x.end-x.lo;++it) {
            int s=it-q.begin();
            if(s==j)++self;
            adj.push_back({j,start[s]});start[s]=int(adj.size()-1);++deg[j];
        }
        if(!deg[j])ready.push_back(j);
    }
    int stuck=byte,waves=0;
    for(int j=0;j<int(ready.size());j++){
        int v=ready[j];stuck-=q[v].end-q[v].lo;waves=std::max(waves,level[v]);
        for(int e=start[v];e>=0;e=adj[e].prev) {
            int t=adj[e].dst;
            level[t]=std::max(level[t],level[v]+1);
            if(!--deg[t]) ready.push_back(t);
        }
    }
    std::cout<<block<<','<<K<<','<<int(sides)<<','<<q.size()<<','<<byte<<','<<adj.size()<<','<<self<<','<<waves<<','<<n-ready.size()<<','<<stuck<<'\n';
}
int main(int argc,char** argv){
    if(argc!=2)return 1;
    Geometry z;
    std::cout<<"block,k,sides,requested,bytes,edges,self,waves,blocked,left\n";
    for(int i=0;i<431;i++){
        auto c=read(stem(argv[1],i));
        if(c.n<800000)continue;
        crossing::Stats s;
        auto p=project(c,counts(c));
        Segments g(c,p,false,s);
        Extremal tr(s);
        assert(tr.run(g));
        auto& a=tr.items;
        int j=g.root,off=0;
        for(int l=0;l<s.chains;l++){
            auto& t=a[j];
            t.offset=off;off+=t.width+a[t.next].height;j=t.next;
        }
        assert(j==g.root&&off==p.output);
        z.audit(c,p,g,a);
        for(int k:{0,4,8,16,32,64}) for(bool sides:{false,true})if(k||!sides)test(i,a,g.root,k,sides);
    }
    std::cerr<<"copies "<<z.cnt<<" mass "<<z.transitions<<" minima "<<z.sum<<" multi "<<z.multi
             <<" sum-slack "<<z.slack<<" max-slack "<<z.m<<"\n";
}
