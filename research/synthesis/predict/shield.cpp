#include "shield.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace predict;
void test(const ColumnWord& u,int cost,int id=-1){
    Fence f(u);predict::Plan v(u,-cost);
    for(int it=0;it<7;it++){
        Geometry g;g.run(u,v);
        f.refresh(u,v);
        if(id>=0)
            std::cout<<id<<','<<u.n<<','<<u.runs.size()<<','<<cost<<','<<it<<','<<v.runs<<','<<v.groups<<','<<g.retained<<','<<g.both<<','<<g.ports<<','<<g.enters<<','<<g.exits<<','<<g.nl<<','<<g.nf<<','<<g.nlf<<','<<f.pieces<<','<<g.primary<<','<<g.retained+cost*g.nlf<<'\n';
        auto next=predict::Plan(u,cost,false,&f.split);
        if(id<0){
            int m=u.runs.size(),mx=0,h=0;
            for(int mask=0;mask<(1<<m);mask++){
                int a=-1,z=0;
                for(int i=0;i<m;i++)if(mask>>i&1){
                    auto t=u.runs[i];z+=t.w-(a!=t.a)*cost;a=t.a;
                }else if(f.split[i])a=-1;
                mx=std::max(mx,z);
            }
            int a=-1;
            for(int i=0;i<m;i++)if(next.take[i]){
                auto t=u.runs[i];h+=t.w-(a!=t.a)*cost;a=t.a;
            }else if(f.split[i])a=-1;
            assert(h==mx);
        }
        v=std::move(next);
    }
}
int main(int argc,char**argv){
    std::mt19937 g(11225);
    for(int j=0;j<4000;j++){
        Bytes x;int m=2+g()%7;
        for(int k=1+g()%12;k;k--)x.insert(x.end(),1+g()%24,Byte(g()%m));
        test(ColumnWord::source(make_tape(from(x,g()%x.size()))),1+g()%25);
    }
    std::cerr<<"4000 trials over seven rounds\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,cost,round,matched,groups,m,both,ports,open,close,l,f,joint,regions,primary,score\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto u=ColumnWord::source(Tape::load(stem(argv[1],i)));
        for(int cost:{8,16,24,32})test(u,cost,i);
    }
}
