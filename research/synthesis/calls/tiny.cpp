#include "forward.hpp"
#include <random>
using namespace calls;
// Independent global test at every occupied height. Materialize the
// complete induced trajectory on widths up to h and distinguish paths
// that meet the same destination via different interior strips.
void oracle(const Builder& u){
    auto& g=u.col;
    int n=g.n;
    std::set<int> widths;
    vector<int> lf(n),rank(n),p(n);
    for(int j:g.L){
        auto& a=g.e[j];widths.insert(a.w);
        for(int k=0;k<a.w;++k){lf[a.l+k]=a.f+k;rank[a.l+k]=j;}
    }
    for(int w:widths)if(w>1){
        vector<vector<int>> word(n);
        for(int i=0;i<n;i++)if(u.width(rank[i])<=w){
            int x=lf[i];
            vector<int> route={rank[i]};
            while(u.width(rank[x])>w){
                route.push_back(rank[x]);x=lf[x];
                assert(int(route.size())<=n);
            }
            p[x]=i;
            word[x]=std::move(route);
        }
        for(int k:g.L)if(u.width(k)==w){
            int j=u.lower(k);
            bool eq=true;
            for(int x=j+1;x<j+w;x++)eq&=word[x]==word[j]&&p[x]==p[j]+x-j;
            assert((u.g[k].prev>=0)==eq);
            if(eq)assert(u.g[k].prev==rank[p[j]]);
        }
    }
}
int main(int argc,char**argv) {
    int cases=0,full=0;
    auto check=[&](const Column& c) {
        ++cases;
        if(diag::Dense(c).period!=c.n)return;
        ++full;
        Order d;d.load(c);
        Builder u(d);u.build();u.cover();oracle(u);u.verify(c);
        Builder v(d);v.build(true);v.cover();v.verify(c);
        for(int j:d.L){
            auto a=u.g[j],b=v.g[j];
            assert(a.prev==b.prev&&a.next==b.next&&a.span==b.span&&a.beginpos==b.beginpos&&a.count==b.count);
            for(int i=0;i<a.count;i++) {
                auto x=u.children[a.begin+i],y=v.children[b.begin+i];
                assert(x.id==y.id&&x.delta==y.delta);
            }
        }
    };
    diag::synthetic(check);
    std::mt19937 rng(57503);
    for(int i=0;i<10000;++i) {
        Bytes raw;
        int n=4+rng()%200;
        while(int(raw.size())<n)raw.insert(raw.end(),1+rng()%18,Byte(rng()%3));
        check(diag::encode(raw));
    }
    std::cout<<"cases "<<cases<<" full "<<full<<"\n";
    (void)argc;(void)argv;
}
