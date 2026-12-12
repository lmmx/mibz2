#include "check.hpp"
#include <random>
using namespace exterior;
using anonq::Tape;
using anonq::make_tape;
int trials=0,exact=0,inner=0,ties=0;
void test(const Column& c,const ColumnWord& u,const vector<char>& mask,int id=-1,int cost=0,const Bytes& ref={}){
    Section s(u,mask);++trials;
    Bands h(c.n,s.w);
    if(!h.run()){++inner;assert(id<0&&Dense(c).period<c.n);return;}
    Decode d(s,h.book,h.table());auto z=d.emit(c.n);
    if(id<0){
        audit(h);Dense a(c);
        auto y=a.scalar(c.primary);
        assert(bool(z)==bool(a.period==c.n&&y));
        if(z){assert(z==y);++exact;}else ++ties;
        return;
    }
    assert(z&&z->size()+4==ref.size()&&std::equal(z->begin(),z->end(),ref.begin()+4)&&crc(*z)==c.crc);
    auto v=h.b;
    std::cout<<id<<','<<c.n<<','<<c.runs.size()<<','<<cost<<','<<h.m<<','<<s.w.size()<<','<<v.seeds<<','<<v.paid<<','<<v.skips<<','<<v.seen<<','<<v.retries<<','<<v.passes<<','<<v.rank<<','<<v.find<<','<<v.calls<<','<<v.offered<<','<<v.cut<<','<<v.joins<<','<<v.maxgap<<','<<v.first<<','<<v.at1<<','<<v.live<<','<<v.band<<','<<v.empty<<','<<v.longest<<','<<h.book.rules.size()-257<<','<<z->size()<<','<<crc(*z)<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 g(3322);
    synthetic([&](const Column& c){
        auto u=ColumnWord::source(make_tape(c));vector<char> mask(u.runs.size());
        for(auto& a:mask)a=g()%2;
        test(c,u,mask);for(auto& a:mask)a=!a;test(c,u,mask);
    });
    for(int i=0;i<6000;i++){
        Bytes x;int m=2+g()%9;
        for(int k=1+g()%32;k;k--)x.insert(x.end(),1+g()%12,Byte(g()%m));
        auto c=i%2?encode(x):from(x,g()%x.size());auto u=ColumnWord::source(make_tape(c));
        test(c,u,predict::Plan(u,int(g()%13)-6).take);
    }
    std::cerr<<trials<<" trials "<<exact<<" decodes "<<inner<<" internal cycles "<<ties<<" external or malformed\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,cost,m,w,seeds,paid,skips,seen,retry,passes,rank,find,expose,offered,cut,join,k,one,first,live,bands,empty,longest,rules,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto c=read(p);auto u=ColumnWord::source(t);
        for(int cost:argc>3?vector<int>{std::atoi(argv[3])}:vector<int>{-16,-4,-1}){
            test(c,u,predict::Plan(u,cost).take,i,cost,file(p+".block"));
        }
    }
}
