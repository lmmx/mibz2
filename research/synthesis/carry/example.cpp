#include "cross.hpp"
using namespace cut;
int main(){
    V l(16,6);l.resize(112,7);Tree t(l);Model m(t);
    auto u=m.high(8);
    for(int a=0;a<=1;a++){
        assert(u[a].at==6&&u[a].count==1);
        for(int j=0;j<N;j++){
            Action v=m.low(u[a].state,j);
            assert(v.at==4+a&&v.count==1&&!v.end());
        }
        std::cout<<"prefix "<<a<<" final "<<12+a<<" leaves 2 end 0 suffixes "<<N<<'\n';
    }
    // A sharp example at k=1+ell-1. No terminal by depth 4.
    V q(2,3);q.resize(14,4);Tree r(q);Model f(r);auto z=f.high(2);
    for(int a=0;a<=1;a++){
        for(int j=0;j<16;j++)assert(!f.low(z[a].state,j,4).end());
        int hit=0;for(int j=0;j<32;j++)hit+=f.low(z[a].state,j,5).end();
        std::cout<<"delay prefix "<<a<<" end hits at 4 "<<0<<" at 5 "<<hit<<'\n';
        assert(hit==(a?0:2));
    }
}
