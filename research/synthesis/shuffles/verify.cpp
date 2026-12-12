#include "field.hpp"
#include <iostream>
#include <random>
using namespace field;
void one(const Column& c,int id,int large){
    Counts h;Fields g;
    g.build(c,h);
    int k=g.solve(h);
    // Independent dense check. A phase is a row property even if the
    // primary has a short period. Count all roots of the pattern.
    Dense d(c);
    Bytes l(c.n),slot(c.n);
    for(auto x:c.runs){
        std::fill_n(l.begin()+x.source,x.len,Byte(x.symbol));
        std::fill_n(slot.begin()+x.source,x.len,Byte(x.len<=16));
    }
    std::array<Bits,37> truth;
    std::array<int,GROUPS> pos{};
    for(int j=1;j<=36;++j) truth[j].resize(g.phase[j].size());
    vector<int> at(c.n,-1);
    for(int i=0;i<c.n;++i) {
        int z=group(type(l[i]),type(d.f[i]));
        if(z)at[i]=pos[z]++;
    }
    int fields=0,vs=0;
    Bytes in(c.n);
    for(int i=0;i<c.n;++i) if(l[i]=='$') {
        int j=1,x=i;
        for(;j<=36;++j,x=d.psi[x]) {
            auto want=(j==9 || j==14 || j==19 || j==24)?M:H;
            if(type(d.f[x])!=want)break;
        }
        if(j<=36)continue;
        ++fields;
        x=i;
        for(j=1;j<=36;++j,x=d.psi[x]) {
            assert(at[x]>=0);
            set(truth[j],at[x]);
            assert(!in[x]);in[x]=1;vs+=slot[x];
        }
    }
    assert(fields==k && truth==g.phase && pos==g.size);
    int bands=0;
    for(int i=0;i<c.n;++i)bands+=in[i]&&(!i||!in[i-1]);
    if(id>=0) std::cout<<id<<','<<large<<','<<c.n<<','<<g.dollars<<','<<k<<','<<vs<<','<<bands<<','
         <<h.setup<<','<<h.ports<<','<<h.groups<<','<<h.records<<','<<h.single<<','
         <<h.forward<<','<<h.backward<<','<<h.extract<<','<<h.deposit<<','<<h.edge<<','
         <<h.source<<','<<h.dest<<'\n';
}
int main(int argc,char**argv){
    if(argc==1) {
        std::mt19937 rng(783);
        Bytes alphabet{'$', '1','a','F','-','b',0,'X'};
        for(int t=0;t<3000;++t) {
            Bytes b(1+rng()%55);
            for(auto& c:b) c=alphabet[rng()%alphabet.size()];
            if(t%3) {
                for(int i=int(1+rng()%3);i;--i){
                    b.push_back('$');
                    for(int j=1;j<=36;++j)
                        b.push_back(PHASE[j]==HM?'-':alphabet[1+rng()%3]);
                    if(rng()%2) b[b.size()-1-rng()%36]='Z';
                }
                std::rotate(b.begin(),b.begin()+rng()%b.size(),b.end());
            }
            one(t%3?encode(b):from(b,0),-1,-1);
        }
        std::cout<<"3000 mixed, cyclic and interrupted cases\n";return 0;
    }
    std::cout<<"block,large,n,dollars,fields,vs,bands,setup,ports,groups,records,single,forward,backward,extract,deposit,edges,src,dst\n";
    int large=0;
    for(int i=0;i<431;++i) {
        auto c=read(stem(argv[1],i));
        one(c,i,c.n>=450000?large++:-1);
    }
}
