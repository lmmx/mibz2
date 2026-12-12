#include "loose.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace sew;
int trials=0,accept=0,alt=0;
void attempt(const Tape&t,const Column& c,int id=-1,const Bytes& ref={}){
    Raw r(t);Dense d(c);auto direct=d.scalar(t.p);
    bool expected=d.period==c.n&&direct.has_value();
    for(bool tails:{false,true}){
        Loose s(t.p,Scan<false>::acquire(r,t.alphabet),tails);
        std::optional<Bytes> out;
        if(s.run(r,t.alphabet))out=s.emit();
        ++trials;accept+=bool(out);auto b=s.b;alt+=b.alt;
        if(bool(out)!=expected){std::cerr<<"misclassified "<<c.n<<" p "<<t.p<<" period "<<d.period<<" tails "<<tails<<'\n';std::abort();}
        if(out)assert(*out==*direct);
        if(id<0)continue;
        assert(out&&ref.size()==out->size()+4&&std::equal(out->begin(),out->end(),ref.begin()+4)&&crc(*out)==t.crc);
        std::cout<<id<<','<<tails<<','<<c.n<<','<<b.steps<<','<<b.one<<','<<b.bulk<<','<<b.peak<<','<<b.loose<<','<<b.attach<<','<<b.joins<<','<<b.origin<<','<<b.split<<','<<s.hubs.size()<<','<<b.body<<','<<b.shorts<<','<<b.longest<<','<<b.pending<<','<<b.alt<<','<<b.peakstack<<','<<out->size()<<','<<t.crc<<'\n';
    }
}
int main(int argc,char** argv){
    synthetic([](const Column&c){attempt(make_tape(c),c);});
    std::mt19937 g(331);
    for(int k=0;k<5000;k++){
        Bytes x;
        int a=2+g()%26;
        for(int j=1+g()%40;j;j--)x.insert(x.end(),g()%4?1:1+g()%16,Byte(g()%a));
        auto c=k%2?from(x,g()%x.size()):encode(x);
        attempt(make_tape(c),c);
    }
    std::cerr<<trials<<" inputs "<<accept<<" accepted "<<alt<<" pending uses\n";
    if(argc<2)return 0;
    std::cout<<"block,tails,n,steps,one,bulk,peak,loose,attach,joins,origin,split,hubs,body,shorts,longest,pending,alt,stack,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);
        attempt(Tape::load(p),read(p),i,file(p+".block"));
    }
}
