#include "cut.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace predict;
int count=0;
void test(const ColumnWord& u,const Transit& t,int cost,int toll,int id=-1){
    Solve y(u,t,cost,toll);
    ++count;
    if(id<0){
        int r=u.runs.size(),best=10000000;
        auto p=u.psi();vector<int> index;
        for(int i=0;i<r;i++)index.insert(index.end(),u.runs[i].w,i);
        int seen=0;
        for(int i=0;i<u.n;i++)seen+=y.drop[index[i]]&&!y.drop[index[p[i]]];
        assert(seen==y.open);
        vector<char> bits(r);
        for(int h=0;h<1<<r;h++){
            int z=0;
            for(int i=0;i<r;i++){bits[i]=h>>i&1;z+=bits[i]?cost:u.runs[i].w;}
            z+=toll*t.ports(bits);best=std::min(best,z);
        }
        assert(y.obj==best);return;
    }
    std::cout<<id<<','<<u.n<<','<<u.runs.size()<<','<<cost<<','<<toll<<','<<t.a.size()<<','<<y.candidates<<','<<y.edges<<','<<y.g.calls<<','<<y.g.scans<<','<<y.changed<<','<<y.prior<<','<<y.steps<<','<<y.open<<','<<y.obj<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 g(19262);
    for(int j=0;j<6000;j++){
        Bytes x;int m=2+g()%7;
        for(int k=1+g()%12;k;k--)x.insert(x.end(),1+g()%24,Byte(g()%m));
        auto u=ColumnWord::source(make_tape(from(x,g()%x.size())));
        test(u,Transit(u),1+g()%25,g()%24);
    }
    std::cerr<<count<<" exact mask optima\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,cost,toll,arcs,vertices,edges,paths,scans,changed,m,internal,ports,objective\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto u=ColumnWord::source(Tape::load(stem(argv[1],i)));Transit t(u);
        for(int cost:{8,16,24,32})for(int toll:{0,1,2,3,5,8,12,24})test(u,t,cost,toll,i);
    }
}
