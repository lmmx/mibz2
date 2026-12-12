#include "residence.hpp"
using namespace residence;
int main(int argc,char**argv){
    assert(argc==3);
    std::ofstream out(argv[2],std::ios::binary);
    auto wr=[&](u x){out.write((const char*)&x,4);};
    Trace t;Input in;Segments g;Weigh w;
    wide actions=0;
    std::cout<<"block\tn\tdecoded\tactions\tfail\tpoint\tkind\tlines\tdemand\tfree\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        emit_runs(z.used,z.symbol,z.p,in);g.build(in);w.build(in,g);
        t.prepare(in,g,w);t.record(l);
        actions+=t.accepted+1;
        for(u j=0;j<3;j++){
            auto&c=t.row[j];wr(i);wr(j);wr(c.lines);wr(c.count());
            out.write((const char*)c.rows.data(),c.count()*4);assert(out);
            std::cout<<i;
            for(auto val:{z.n,w.exact,t.accepted+1,t.bad,t.pointed,j,c.lines,c.n,c.offers})
                std::cout<<'\t'<<val;
            std::cout<<'\n';
        }
    });
    assert(actions==20562021);
    std::cerr<<"All "<<actions<<" checked, both machines\n";
}
