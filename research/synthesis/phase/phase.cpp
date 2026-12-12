#include "../diagonal/test.hpp"
using namespace diag;
// Colour by the classification of P wires only. Empty chains are excluded.
struct Paths {
    int m=0;
    vector<int> id, depth, length, next;
    Paths(const Column& c,int limit) {
        vector<int> compact(c.n,-1),arrive(c.n,-1);
        for(auto t:c.runs) if(t.len<=limit)
            for(int j=0;j<t.len;j++) arrive[t.dest+j]=t.source+j;
        for(int x=0;x<c.n;x++) if(arrive[x]>=0)compact[x]=m++;
        vector<bool> root(m,true);
        for(int x=0;x<c.n;x++)if(arrive[x]>=0){
            int v=compact[arrive[x]];
            next.push_back(v);
            if(v>=0)root[v]=false;
        }
        id.assign(m,-1);depth.resize(m);
        for(int x=0;x<m;x++) if(root[x]) {
            int w=0;
            for(int y=x;y>=0;y=next[y]) {
                assert(id[y]<0);
                id[y]=length.size();depth[y]=w++;
            }
            length.push_back(w);
        }
        assert(m==std::accumulate(length.begin(),length.end(),0));
    }
};
// Potential t[x] - t[parent[x]], modulo a power of two.
struct Forest {
    vector<int> up,d,size;
    int mask;
    Forest(int n,int k):up(n),d(n),size(n,1),mask(k-1){std::iota(up.begin(),up.end(),0);}
    int head(int i) {
        int y=up[i];
        if(y==i)return i;
        int z=head(y);
        d[i]=(d[i]+d[y])&mask;return up[i]=z;
    }
    // Request t[y]-t[x]=a. Conflict leaves the forest unchanged.
    bool ask(int x,int y,int a) {
        int u=head(x),v=head(y);
        a=(a+d[x]-d[y])&mask;
        if(u==v)return a==0;
        if(size[v]>size[u]){std::swap(v,u);a=(-a)&mask;}
        up[v]=u;d[v]=a;size[u]+=size[v];return true;
    }
    int read(int x){head(x);return d[x];}
};
void measure(const Column& c,int limit,int k,int block) {
    Paths g(c,limit);
    int n=g.length.size(),mask=k-1;
    if(!n)return;
    Forest f(n,k);
    int bad=0,mandatory=0;
    for(int i=1;i<g.m;i++){
        bool ok=f.ask(g.id[i-1],g.id[i],g.depth[i-1]-g.depth[i]);
        bad+=!ok;
        mandatory+=!ok && g.id[i-1]==g.id[i];
    }
    int variants[4][2]={};
    for(int a=0;a<4;a++) {
        vector<int> x(g.m);
        int cuts=0,pieces=1;
        for(int i=0;i<g.m;i++) {
            int j=g.id[i],d=g.depth[i];
            int t=a==0?0:a==1?(-g.length[j]):a==2?f.read(j):f.read(j)-f.read(g.id[0]);
            x[i]=(d+t)&mask;
            if(i&&x[i]!=x[i-1])++pieces;
            cuts+=!d || !x[i];
        }
        for(int i=0;i<g.m;i++)if(g.next[i]>=0)assert(x[g.next[i]]==((x[i]+1)&mask));
        if(a>=2)assert(pieces==bad+1);
        assert(cuts>=n);
        variants[a][0]=pieces;variants[a][1]=cuts;
    }
    // Free global additive shift minimises packet cuts after synchronization.
    vector<int> tally(k);
    for(int i=0;i<g.m;i++)if(g.depth[i])++tally[(g.depth[i]+f.read(g.id[i]))&mask];
    int best=*std::min_element(tally.begin(),tally.end())+n;
    if(block<0)return;
    std::cout<<block<<','<<k<<','<<g.m<<','<<n<<','<<mandatory;
    for(int v:{0,1,2})std::cout<<','<<variants[v][0]<<','<<variants[v][1];
    std::cout<<','<<best<<'\n';
}
int main(int argc,char** argv){
    assert(argc==2);
    synthetic([](const Column& c){
        if(Dense(c).period!=c.n)return;
        for(int k:{2,4,8})for(int t:{1,2,3,4,8,16}) {
            if(std::any_of(c.runs.begin(),c.runs.end(),[&](auto v){return v.len>t;}))
                measure(c,t,k,-1);
        }
    });
    std::cout<<"block,k,m,paths,forced,left,leftpcs,right,rightpcs,forest,forestpcs,rotatedpcs\n";
    for(int i=0;i<431;i++){
        auto c=read(stem(argv[1],i));if(c.n<65536)continue;
        for(int k:{2,4,8})measure(c,16,k,i);
    }
}
