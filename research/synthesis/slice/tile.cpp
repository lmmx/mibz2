#include "consume.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace slicer;
using anonq::make_tape;
using anonq::Tape;
int cases=0,good=0,failed=0,eligible=0,cycles=0,partial=0;
void test(const Column& c,const suffix::ColumnWord& u,const vector<char>& mask,bool group,int absorb,int id=-1,int cost=0,const Bytes& ref={}){
    Section s(u,mask);
    Init v(s.w,group);Tile t;v.build(t,s.w,c.n,absorb);++cases;
    bool ok=t.run(c.n);auto b=t.b;partial+=b.partial;
    if(!ok){assert(id<0&&Dense(c).period<c.n);++failed;return;}
    ++eligible;
    Read r(s,t);
    auto a=r.emit(c.n);
    if(id<0){
        Dense d(c);r.audit(c);auto truth=d.scalar(c.primary);
        assert(bool(a)==bool(d.period==c.n&&truth));
        if(a){assert(a==truth);++good;}
        else ++cycles;
        return;
    }
    assert(a&&a->size()+4==ref.size()&&std::equal(a->begin(),a->end(),ref.begin()+4)&&crc(*a)==c.crc);
    std::cout<<id<<','<<c.n<<','<<c.runs.size()<<','<<cost<<','<<absorb<<','<<group<<','<<s.queue.size()<<','<<s.w.size()<<','<<v.first.size()-1<<','<<b.init<<','<<b.initial<<','<<b.steps<<','<<b.same<<','<<b.paired<<','<<b.cut<<','<<b.unmatched<<','<<b.split<<','<<b.closures<<','<<b.partial<<','<<b.pairs<<','<<b.both<<','<<b.exits<<','<<b.copy<<','<<b.project<<','<<b.groups<<','<<b.maxlist<<','<<t.book.v.size()-257<<','<<b.longest<<','<<a->size()<<','<<crc(*a)<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 g(13923);
    synthetic([&](const Column& c){
        auto u=suffix::ColumnWord::source(make_tape(c));
        vector<char> mask(u.runs.size());
        for(auto& t:mask)t=bool(g()&1);
        for(int h:{0,1,2})test(c,u,mask,true,h);
    });
    for(int it=0;it<3000;it++){
        Bytes x;int m=2+g()%8;
        for(int k=1+g()%64;k;k--)x.insert(x.end(),1+g()%12,Byte(g()%m));
        auto c=it%2?encode(x):from(x,g()%x.size());
        auto u=suffix::ColumnWord::source(make_tape(c));
        for(int h:{0,1,2})test(c,u,predict::Plan(u,1+g()%10).take,g()%2,h);
    }
    std::cerr<<cases<<" trials "<<good<<" scalar outputs "<<failed<<" internal cycles "<<cycles<<" outer refusals "<<partial<<" proper slices\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,cost,absorb,group,m,pieces,labels,nodes,holes,steps,self,paired,cut,detach,splits,paths,partial,pairs,both,mixed,copy,carry,groups,maxlist,words,longest,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto c=read(p);auto u=suffix::ColumnWord::source(t);
        for(int cost:{-16,16,32}){
            auto mask=predict::Plan(u,cost).take;
            if(cost<0)test(c,u,mask,false,0,i,cost,file(p+".block"));
            for(int h:{0,1,2})test(c,u,mask,true,h,i,cost,file(p+".block"));
        }
    }
}
