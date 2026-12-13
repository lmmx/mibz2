#include "gaporder.hpp"
using namespace gaporder;
int main(int argc,char**argv){
    assert(argc==2);Search g;Changed c;Bytes data;
    std::cout<<"block\tn\tchords\ttriples\tnear_height\tfar_height\theight\ti\tj\tchanged_L\tchanged_text\tchanged_boundaries\tsame_runs\tsame_widths\tchanged_symbols\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&file){
        if(data.empty())data=file;
        Scan s(l.raw,l.when);Switch w=g.run(s,z.l);
        c.replay(s,z.l,z.p,w);c.mtf(z,data);
        assert(g.open.size()+1==z.runs.size());
        std::cout<<i;
        for(u j:{z.n,u(g.open.size()),g.permitted,g.near.height(),g.far.height(),w.height(),
                w.i,w.j,c.distance,c.letters,c.runs,c.same,c.width,c.edits})std::cout<<'\t'<<j;
        std::cout<<std::endl;
    });
}
