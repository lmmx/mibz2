#include "uncross.hpp"
using namespace uncross;
int main(int argc,char**argv){
    assert(argc==2);Chains c;Bound q;
    std::cout<<"block\tn\tends\tlongest\tgood";
    for(u j=0;j<4;j++)std::cout<<"\tmass"<<j<<"\tcount"<<j<<"\tgroups"<<j<<"\troot"<<j;
    std::cout<<'\n';
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        c.build(z.l,l.when);assert(c.ends.size()+1==z.runs.size());
        u longest=0,good=0;
        for(auto&e:c.ends){longest=std::max(longest,e.weight);good+=e.weight>1;}
        std::cout<<i<<'\t'<<z.n<<'\t'<<c.ends.size()<<'\t'<<longest<<'\t'<<good;
        for(u j=0;j<4;j++){
            u m=j*z.n/4;
            u w=q.price(z.n,c.ends,m),r=q.first,bins=q.groups;
            u h=q.price(z.n,c.ends,m,true);
            assert(h<=w&&w<z.n&&h<=c.ends.size());
            std::cout<<'\t'<<w<<'\t'<<h<<'\t'<<bins<<'\t'<<r;
        }
        std::cout<<std::endl;
    });
}
