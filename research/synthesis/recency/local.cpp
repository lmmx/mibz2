#include "local.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace recency;
int total=0;
template<int K> void test(const Bytes&r,int m,int id=-1,int n=0){
    Threads a;a.build<K>(r,m,id<0||id<20);a.audit(r,m);++total;
    auto b=a.b;
    if(id>=0)std::cout<<id<<','<<n<<','<<m<<','<<r.size()<<','<<K<<','<<b.shorts<<','<<b.miss<<','<<b.deep<<','<<b.pushes<<','<<b.moves<<','<<b.least<<','<<b.top<<','<<b.free<<','<<b.peak<<','<<b.unit<<','<<b.jumps<<','<<b.spaces<<','<<b.longest<<','<<a.chain<<','<<b.local<<'\n';
}
void small(){
    for(int m=1;m<=5;m++){
        int k=1;
        for(int n=1;n<=6;n++){
            k*=m;
            for(int j=0;j<k;j++){
                Bytes r;
                for(int i=0,u=j;i<n;i++,u/=m)r.push_back(u%m);
                test<1>(r,m);test<2>(r,m);test<4>(r,m);test<8>(r,m);
            }
        }
    }
    std::mt19937 rng(81);
    for(int m=1;m<=256;m++)for(int j=0;j<20;j++){
        Bytes r;
        for(int n=1+rng()%1600;n;n--)r.push_back(j<3?std::min(m-1,j):rng()%m);
        test<4>(r,m);test<8>(r,m);test<16>(r,m);test<32>(r,m);test<64>(r,m);test<125>(r,m);
    }
    std::cerr<<total<<" exact forward and reverse tests\n";
}
int main(int argc,char** argv) {
    small();if(argc<2)return 0;
    std::cout<<"block,n,sigma,events,k,short,cold,deep,push,shift,min_shift,front,lt8,max_shift,distinct,cross32,sum_gap,max_gap,depth,gt8\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto t=Tape::load(stem(argv[1],i));Raw z(t);auto c=diag::read(stem(argv[1],i));
        int m=t.alphabet.size();
        assert(z.n==c.n&&z.width.size()==c.runs.size());
        for(size_t j=0;j<z.width.size();j++)assert(z.width[j]==c.runs[j].len);
        test<4>(z.rank,m,i,z.n);test<8>(z.rank,m,i,z.n);test<16>(z.rank,m,i,z.n);
        test<32>(z.rank,m,i,z.n);test<64>(z.rank,m,i,z.n);
    }
}
