#include "local.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace predict;
int cases=0;
void test(const ColumnWord& u,const Transit& t,int price,int toll,int id=-1){
    Overlap x(u,price,toll);++cases;
    auto a=x.local(u.n);
    for(int j=0;j<int(a.size());j++){
        const auto& z=a[j];
        vector<char> mask(u.runs.size());
        for(int k=0;k<int(x.m.size());k++)mask[x.m[k].run]=z.y[k];
        assert(t.ports(mask)==z.port);
        if(id<0){
            auto v=x.changes(z.y);
            for(int k=0;k<int(x.m.size());k++){
                auto m=z.y;m[k]^=1;
                assert(x.measure(m,u.n).fee-z.fee==(m[k]?-v[k]:v[k]));
            }
            auto truth=Solve(u,t,price,toll);assert(z.fee>=truth.obj);
        }else{
            std::cout<<id<<','<<u.n<<','<<price<<','<<toll<<','<<j<<','<<x.m.size()<<','<<x.hits<<','<<x.a.size()<<','<<z.add<<','<<z.remove<<','<<z.spent<<','<<z.num<<','<<z.port<<','<<z.fee<<'\n';
        }
    }
}
int main(int argc,char**argv){
    std::mt19937 g(18272);
    for(int j=0;j<10000;j++){
        Bytes x;int m=2+g()%15;
        for(int k=1+g()%38;k;k--)x.insert(x.end(),1+g()%44,Byte(g()%m));
        auto u=ColumnWord::source(make_tape(from(x,g()%x.size())));
        test(u,Transit(u),1+g()%32,g()%24);
    }
    std::cerr<<cases<<" trials with every marginal\n";
    if(argc<2)return 0;
    std::cout<<"block,n,cost,toll,policy,candidates,merge,pairs,added,removed,m,internal,ports,objective\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto u=ColumnWord::source(Tape::load(stem(argv[1],i)));Transit t(u);
        for(int cost:{16,24})for(int toll:{1,2,5})test(u,t,cost,toll,i);
    }
}
