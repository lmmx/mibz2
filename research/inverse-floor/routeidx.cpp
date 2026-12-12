#include "powers.hpp"
using namespace powers;
int main(int argc,char**argv){
    assert(argc==3);
    std::ifstream in(argv[1],std::ios::binary);std::ofstream out(argv[2],std::ios::binary);
    auto put=[&](u x){out.write((char*)&x,sizeof(x));};
    Spectrum s;Delivery d;
    for(u i=0;i<431;i++){
        d.load(in,i);s.init(d);if(s.positions.empty())continue;
        put(i);put(d.m);put(u(s.positions.size()));
        out.write((const char*)d.cursor.data(),4*d.cursor.size());
        for(auto&g:s.positions){
            put(u(g.size()));out.write((const char*)g.data(),4*g.size());
        }
    }
    assert(in.peek()==EOF&&out);
}
