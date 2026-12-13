#include "probeproof.hpp"
using namespace probeproof;
int main(int argc,char**argv){
    assert(argc==7);
    File file=load(argv[2]);
    u k=std::stoul(argv[3]),team=std::stoul(argv[4]);assert(k<team);
    std::ifstream f(argv[5],std::ios::binary);assert(f);
    std::ofstream hist(argv[6]);assert(hist);
    Frozen reference;Bytes bytes;
    Target first,other;
    Mutation examine;
    Prices rates[2][4];
    u jobs=0,count=0,sizes=0;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&data){
        reference.read(f,bytes);
        if(i%team!=k)return;
        first.compute(z,l);assert(first.t==reference&&bytes==l.decoded);
        auto src=first.fields(l);
        for(auto&set:rates)for(u j=0;j<4;j++)set[j].reset(src[j].n);
        examine.start(z,data);
        for(auto&r:file[i]){
            examine.change(z,l,r,data);
            auto&y=examine.other;auto&q=examine.one;
            other.compute(y,q);
            assert(other.t.n==first.t.n&&first.t.pool.size()==other.t.pool.size()&&
                other.t.marks.size()==first.t.marks.size()&&first.c.names==other.c.names&&
                first.c.distinct==other.c.distinct&&first.c.uses==other.c.uses&&
                first.c.litbytes==other.c.litbytes);
            auto dst=other.fields(q);
            bool equal=src[2].n==dst[2].n;
            std::cout<<i<<'\t'<<r.group<<'\t'<<examine.lo<<'\t'<<examine.hi<<'\t'
                <<examine.flips<<'\t'<<src[2].n<<'\t'<<dst[2].n<<'\t'<<equal;
            for(u j=0;j<4;j++){
                auto x=src[j],a=dst[j];
                rates[0][j].add(x.v,a.v,a.n,&std::cout);
                if(equal)rates[1][j].add(x.v,a.v,a.n);
            }
            std::cout<<'\n';count++;sizes+=equal;
        }
        for(u a=0;a<2;a++)for(u j=0;j<4;j++)rates[a][j].dump(hist,i,Target::names[j],a);
        std::cout.flush();hist.flush();jobs++;
        if(!file[i].empty())std::cerr<<"block "<<i<<" alternatives "<<file[i].size()
            <<" so far "<<count<<" equal "<<sizes<<'\n';
    });
    assert(f.peek()==EOF&&std::cout&&hist);
    std::cerr<<"shard "<<k<<" jobs "<<jobs<<" verified "<<count<<" unchanged lengths "<<sizes<<"\n";
}
