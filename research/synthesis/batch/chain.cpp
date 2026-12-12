#include "predict.hpp"
#include <random>
using namespace batch;
using anonq::Tape;
using anonq::make_tape;
int total=0,events=0,exact=0;
void test(const Column& c,const ColumnWord& u,const vector<char>& m,int bits,bool bywidth,int tag=0,int id=-1,const Bytes& ref={}){
    Section s(u,m);Groups t(s.w,bits,bywidth);Chain v(c.n);
    int price=batch::predict(c.n,t);
    ++total;
    if(id<0){
        v.end.resize(s.w.size());int i=0;
        for(int j=0;j<int(t.bin.size());j++){
            bool pass=v.window(t,j,i);assert(pass);++events;
            i+=t.bin[j].count;
            compare(c.n,t,v,i);
        }
    }else{bool ok=v.run(t);assert(ok);}
    auto h=v.b;assert(h.steps==price);
    Decode d(s,v.book,v.table());auto z=d.emit(c.n);
    if(id<0){
        Dense a(c);assert(z==a.scalar(c.primary));exact+=bool(z);return;
    }
    assert(z&&z->size()+4==ref.size()&&std::equal(z->begin(),z->end(),ref.begin()+4)&&crc(*z)==c.crc);
    std::cout<<id<<','<<c.n<<','<<tag<<','<<bits<<','<<bywidth<<','<<t.order.size()<<','<<v.m<<','<<h.classes<<','<<h.mass<<','<<h.acts<<','<<h.steps<<','<<h.one<<','<<h.exact<<','<<h.simple<<','<<h.pure<<','<<h.width<<','<<h.scans<<','<<h.outside<<','<<h.cuts<<','<<h.in<<','<<h.pairs<<','<<h.live<<','<<h.peak<<','<<z->size()<<','<<crc(*z)<<'\n';
}
int main(int argc,char**argv){
    std::mt19937 g(3398);
    auto small=[&](const Column& c){
        if(Dense(c).period!=c.n)return;
        auto u=ColumnWord::source(make_tape(c));vector<char> m(u.runs.size());
        for(auto& a:m)a=bool(g()%3);
        test(c,u,m,1+g()%4,g()%2);
    };
    synthetic(small);
    for(int i=0;i<2000;i++){
        Bytes x;int m=2+g()%9;
        for(int k=1+g()%18;k;k--)x.insert(x.end(),1+g()%11,Byte(g()%m));
        small(encode(x));
    }
    std::cerr<<total<<" primitive systems "<<events<<" windows "<<exact<<" decodes\n";
    if(argc<2)return 0;
    std::cout<<"block,n,tag,bits,order,r,m,levels,live,acted,steps,unit,equal,simple,pure,max,scan,skip,cuts,prep,binary,bands,peak,out,crc\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);auto c=read(p);auto u=ColumnWord::source(t);
        auto ref=file(p+".block");
        for(int tag:{-16,0}){
            auto m=predict::Plan(u,tag).take;
            for(int bits:{1,2,4,32}){
                test(c,u,m,bits,true,tag,i,ref);
                if(bits==2||bits==32)test(c,u,m,bits,false,tag,i,ref);
            }
        }
    }
}
