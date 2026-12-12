#include "check.hpp"
#include <random>
using namespace levels;
int tests=0,checks=0,declined=0,finished=0;
void test(const Column& c,const Tape& x,int bits,int cut,int id=-1,const Bytes& ref={}){
    Program p(bits,cut);p.compile(x);++tests;
    assert(p.n==c.n);
    Links v(p);
    if(id<0){
        for(int i=N-1;i>=0;i--)if(!p.ops[i].empty()){
            if(!v.stage(i)){++declined;assert(Dense(c).period<c.n);return;}
            if(Dense(c).period==c.n){audit(c,v,i);++checks;}
        }
    }else{bool ok=v.run();assert(ok);}
    Final z(v);auto b=z.emit();auto t=v.b;
    if(id<0){
        Dense d(c);auto y=d.scalar(c.primary);
        assert(bool(b)==bool(d.period==c.n&&y));
        if(b){assert(b==y);++finished;}
        return;
    }
    assert(b&&b->size()+4==ref.size()&&std::equal(b->begin(),b->end(),ref.begin()+4)&&crc(*b)==c.crc);
    std::cout<<id<<','<<c.n<<','<<c.runs.size()<<','<<cut<<','<<bits<<','<<p.operations<<','<<p.visits<<','<<p.moves<<','<<p.m<<','<<t.initial<<','<<t.pass<<','<<t.old<<','<<t.step<<','<<t.unit<<','<<t.simple<<','<<t.equal<<','<<t.split<<','<<t.opposite<<','<<t.clip<<','<<t.skips<<','<<t.moved<<','<<t.left<<','<<t.peak<<','<<t.largest<<','<<t.farthest<<','<<t.active<<','<<z.bands<<','<<z.distinct<<','<<z.raw<<','<<z.longest<<','<<b->size()<<','<<crc(*b)<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 g(7321);
    auto small=[&](const Column& c){
        auto t=make_tape(c);test(c,t,1,0);test(c,t,1+g()%4,1+g()%5);
    };
    synthetic(small);
    for(int i=0;i<2800;i++){
        Bytes x;int m=2+g()%8;
        for(int k=1+g()%36;k;k--)x.insert(x.end(),1+g()%12,Byte(g()%m));
        small(i%2?encode(x):from(x,g()%x.size()));
    }
    std::cerr<<tests<<" systems "<<checks<<" levels checked "<<declined<<" internal cycles "<<finished<<" finished decodes\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,cut,bits,ops,counts,moves,m,abc,passes,live,steps,unit,simple,equal,split,cross,clip,skip,move,left,peak,width,far,bands,bytes,words,spelling,longest,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto c=read(p);auto ref=file(p+".block");
        for(int k:{16,4,1,0})for(int h:{1,2})test(c,t,h,k,i,ref);
    }
}
