#include "repair.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace dilate;
using namespace anonq;
int cases=0,good=0,failed=0,eligible=0,cycles=0,largest=0;
void test(const Column& c,const suffix::ColumnWord& u,const vector<char>& mask,int id=-1,int cost=0,const Bytes& ref={}){
    Section s(u,mask);
    Lift a(s.w,u.n);bool ok=a.run();
    assert(ok);++cases;
    auto b=a.b;
    eligible+=!a.y.empty();cycles+=b.broken>0;largest=std::max(largest,b.deep);
    dilate::Reader v(s,a);
    if(id<0)v.audit(c);
    auto answer=v.emit(c.n);
    if(id<0){
        Dense d(c);auto z=d.scalar(c.primary);
        assert(bool(answer)==bool(d.period==c.n&&z));
        if(answer){assert(answer==z);++good;}
        else ++failed;
        return;
    }
    assert(answer&&answer->size()+4==ref.size()&&std::equal(answer->begin(),answer->end(),ref.begin()+4)&&crc(*answer)==c.crc);
    std::cout<<id<<','<<c.n<<','<<c.runs.size()<<','<<cost<<','<<a.m<<','<<s.w.size()<<','<<a.y.size()<<','<<b.needed<<','<<b.paths<<','<<b.probes<<','<<b.broken<<','<<b.roots<<','<<b.children<<','<<b.extra<<','<<b.area<<','<<b.deep<<','<<b.widest<<','<<b.top<<','<<b.spans<<','<<b.paid<<','<<a.g.thick.size()<<','<<v.spine.steps<<','<<v.bands<<','<<v.clips<<','<<answer->size()<<','<<crc(*answer)<<'\n';
}
int main(int argc,char**argv){
    synthetic([](const Column& c){
        auto u=suffix::ColumnWord::source(make_tape(c));
        std::mt19937 g(324891+c.primary*123+c.n);
        vector<char> mask(u.runs.size());
        for(int j=0;j<3;j++){
            for(auto& t:mask)t=bool(g()&1);
            test(c,u,mask);
        }
    });
    std::mt19937 g(13923);
    for(int it=0;it<4000;it++){
        Bytes x;int m=2+g()%8;
        for(int k=1+g()%64;k;k--)x.insert(x.end(),1+g()%12,Byte(g()%m));
        auto c=it%2?encode(x):from(x,g()%x.size());
        auto u=suffix::ColumnWord::source(make_tape(c));
        test(c,u,predict::Plan(u,1+g()%10).take);
    }
    std::cerr<<cases<<" trials "<<good<<" scalar outputs "<<failed<<" rejected "<<eligible<<" with bridges "<<cycles<<" with cycles "<<largest<<" maximal skip\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,cost,m,pieces,bridges,need,straight,probes,breaks,roots,children,moved,area,deep,width,top,spans,skip,remain,steps,bands,clips,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto c=read(p);auto u=suffix::ColumnWord::source(t);
        for(int cost:{-16,16,32})test(c,u,predict::Plan(u,cost).take,i,cost,file(p+".block"));
    }
}
