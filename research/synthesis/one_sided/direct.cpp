#include "direct.hpp"
#include "../anonymous/test_tape.hpp"
using namespace direct;
void check(const Column&c,const Layout&l,const Chart&u){
    auto z=Dense(c);
    Spine s;
    if(!u.good){assert(z.period!=c.n);return;}
    assert(s.build(l.g));
    int j=0,m=0;
    vector<int> st;
    for(int v=s.head;v>=0;v=s.nodes[v].next[0]){
        auto h=s.nodes[v];auto b=u.b.at(j++);
        assert(h.w==b.w&&h.prev[1]==b.x&&b.n==s.rules[h.id].len);
        if(h.id)st.push_back(h.id);
        int t=0;
        while(!st.empty()){
            int q=st.back();st.pop_back();
            if(q<=256){assert(u.bytes[b.s+t]==q-1);++t;}
            else{auto node=s.rules[q];st.push_back(node.l);st.push_back(node.r);}
        }
        assert(t==b.n);
        m+=b.w;
    }
    assert(m==l.m&&j==int(u.b.size()));
}
int main(int argc,char**argv) {
    std::cout<<"block,n,m,rods,f_gaps,l_gaps,bands,heavy,extra,maxdepth,unshared\n";
    for(int i=0;i<(argc<2?0:argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Sizes b;Layout l(t,4096,b);
        Chart o(l.g);assert(o.good);check(read(p),l,o);
        std::cout<<i<<','<<l.n<<','<<l.m<<','<<l.g.thick.size()<<','<<l.g.gap[1].size()<<','<<l.g.gap[0].size()<<','<<o.b.size()<<','<<o.bytes.size()<<','<<o.probes<<','<<o.maxdepth<<','<<o.once<<'\n';
    }
}
