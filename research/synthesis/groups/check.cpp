#include "forecast.hpp"
#include <random>
namespace groups {
using namespace diag;
struct Verify {
    long inputs=0,arcs=0,partial=0,holes=0,pred=0;
    void check(const Column& c,int price){
        Plan p;p.load(c,price);
        Contacts s(p);s.form();s.choose(0);
        ++inputs;
        int r=p.g.size();
        vector<int> group(c.n,-1),rank(c.n),lf(c.n),byte(c.n);
        for(auto a:c.runs)for(int i=0;i<a.len;i++){
            lf[a.source+i]=a.dest+i;byte[a.source+i]=a.symbol;
        }
        int q=0,b=-1;
        for(int i:p.order){
            auto a=p.g[i];int u=0;assert(a.left>b&&a.last>a.first);
            for(int j=a.first;j<a.last;j++){
                auto t=p.chunks[j];assert(t.group==i);
                for(int k=t.start;k<t.end;k++){
                    assert(group[k]<0&&byte[k]==a.a&&k!=c.primary&&lf[k]==a.left+u);
                    group[k]=i;rank[k]=u++;++q;
                }
            }
            assert(u==a.w);b=a.left+u-1;
        }
        assert(q==p.mass);
        vector<int> deg(2*r),xorid(2*r),pairs(r),consumed(c.n);
        int hits=0,prev=-1;
        for(int i=0;i<int(s.e.size());i++){
            auto e=s.e[i];++arcs;partial+=e.last-e.first>1;
            for(int j:{e.u,r+e.v}){deg[j]++;xorid[j]^=i;}
            int n=0,x=-1;
            for(int j=e.first;j<e.last;j++){
                auto h=s.z[j];assert(h.x>x);
                if(x>=0)holes+=h.x-x-1;
                x=h.x+h.k-1;
                for(int k=0;k<h.k;k++){
                    int a=p.g[e.u].left+h.x+k;
                    assert(a>prev&&group[a]==e.v&&rank[a]==e.y+n);
                    ++n;++hits;consumed[a]++;prev=a;
                }
            }
            assert(n==e.k);
            pairs[e.u]=std::max(pairs[e.u],e.k);
        }
        for(int i=0;i<c.n;i++)assert(consumed[lf[i]]==(group[i]>=0&&group[lf[i]]>=0));
        assert(hits==s.s.hits&&s.s.joins==std::accumulate(pairs.begin(),pairs.end(),0));
        // Split incidence has no 2-core, including parallel edges.
        vector<int> a;for(int j=0;j<2*r;j++)if(deg[j]==1)a.push_back(j);
        for(size_t i=0;i<a.size();i++){
            int j=a[i];if(!deg[j])continue;
            int u=xorid[j];auto e=s.e[u];int y=e.u^(r+e.v)^j;
            xorid[y]^=u;--deg[j];if(!--deg[y])continue;
            if(deg[y]==1)a.push_back(y);
        }
        for(int x:deg)assert(!x);
        pred+=s.s.joins;
    }
    void report(){
        std::cerr<<inputs<<" tests, "<<arcs<<" contacts, "<<partial<<" with "<<holes<<" interruptions by position, "<<pred<<" predicted slots\n";
    }
};
}
int main(int argc,char**argv){
    using namespace diag;
    groups::Verify v;
    if(argc>1){
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto c=read(stem(argv[1],i));for(int k:{-16,4,16})v.check(c,k);
        }
    }else{
        synthetic([&](const Column& c){for(int k:{1,2,-1})v.check(c,k);});
        std::mt19937 dice(7);
        for(int i=0;i<15000;i++){
            Bytes b;
            for(int j=dice()%300+2;j>0;j--)b.insert(b.end(),1+dice()%20,Byte(dice()%7));
            auto c=from(b,dice()%b.size());v.check(c,dice()%20+1);
        }
    }
    v.report();
}
