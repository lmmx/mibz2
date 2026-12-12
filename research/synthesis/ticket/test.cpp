#define VISIBLE 1
#include "ticket.hpp"
using namespace ticket;
int main(int argc,char**argv){
    if(argc<2)return 2;
    Machine<true,8,true> a;
    int visits=0,rejected=0,malformed=0;
    U skipped=0;
    V<B> out;
    diag::synthetic([&](const Column&c){
        auto d=diag::Dense(c);
        if(d.period!=c.n){skipped++;return;}
        auto correct=d.scalar(c.primary);
        try{
            a.edit.prepare(c);a.build(c);a.run();a.edit.apply(a.p);
            a.p.direct(out);assert(correct&&out==*correct);
        }catch(Result r){
            if(r==Result::space)rejected++;
            else{assert(!correct);malformed++;}
        }
        visits++;
    });
    std::cerr<<"tiny "<<visits<<' '<<skipped<<' '<<rejected<<' '<<malformed<<'\n';
    std::cout<<"i,slots,words,edits,blocks,old,new,altered,moved,comb,peak,len,crc\n";
    for(int i=0;i<431;i++){
        auto path=diag::stem(argv[1],i);
        auto c=diag::read(path);
        try{
            a.edit.prepare(c);a.build(c);a.run();a.edit.apply(a.p);
            a.p.direct(out);
            U crc=diag::crc(out);assert(crc==c.crc);
            auto truth=diag::file(path+".block");
            assert(out.size()+4==truth.size()&&std::equal(out.begin(),out.end(),truth.begin()+4));
            auto &z=a.edit;U other=0,shared=0;
            for(auto w:z.where)other+=w.rank!=w.slot;
            for(U t=1;t<z.where.size();t++)shared+=z.where[t].slot==z.where[t-1].slot;
            std::cout<<i<<','<<a.p.slots<<','<<a.p.nodes<<','<<z.where.size()<<','<<z.blocks.size()-1
               <<','<<z.literals<<','<<z.packed<<','<<z.altered<<','<<other<<','<<shared<<','<<a.p.top<<','<<out.size()<<','<<crc<<'\n';
        }catch(Result){
            std::cerr<<"failed "<<i<<'\n';return 1;
        }
        if(i%50==0)std::cerr<<i<<'\n';
    }
}
