#include "scan.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace sew;
int trials=0,accept=0;
void attempt(const Tape&t,const Column& c,int id=-1,const Bytes& ref={}){
    Raw r(t);
    auto cuts=Scan<true>::acquire(r,t.alphabet);
    Scan<true> s(t.p,cuts);s.run(r,t.alphabet);
    auto out=s.emit();auto b=s.b;
    Dense d(c);auto direct=d.scalar(t.p);
    int mult=0;Bytes vis(c.n);
    for(int j=0;j<c.n;j++)if(!vis[j]){
        ++mult;
        for(int k=j;!vis[k];k=d.psi[k])vis[k]=1;
    }
    ++trials;
    assert(b.closed==mult);
    if(mult==1)assert(direct==out);
    else assert(!out);
    accept+=bool(out);
    if(id==-1)return;
    if(id>=0)assert(out&&ref.size()==out->size()+4&&std::equal(out->begin(),out->end(),ref.begin()+4)&&crc(*out)==t.crc);
    std::cout<<id<<','<<c.n<<','<<b.runs<<','<<b.step<<','<<b.unit<<','<<b.open<<','<<b.prefix<<','<<b.suffix<<','<<b.join<<','<<b.close<<','<<b.cap<<','<<b.left<<','<<b.right<<','<<b.split<<','<<b.peak<<','<<b.maxlive<<','<<b.depth<<','<<b.maxword<<','<<(out?out->size():0)<<','<<(out?crc(*out):0)<<'\n';
}
int main(int argc,char** argv){
    synthetic([](const Column& c){attempt(make_tape(c),c);});
    std::mt19937 gen(773);
    for(int j=0;j<2000;j++){
        Bytes x;
        for(int i=2+gen()%50;i;i--)x.insert(x.end(),1+gen()%91,Byte(gen()%(1+j%36)));
        auto c=from(x,gen()%x.size());attempt(make_tape(c),c);
    }
    std::cerr<<trials<<" marked inputs "<<accept<<" accepted\n";
    std::cout<<"block,n,runs,steps,unit,open,prepend,append,join,close,cap,left,right,split,peak,live,depth,maxword,out,crc\n";
    for(int a=1,b=1;a+b<=900000;){
        Bytes l(a+b);std::fill_n(l.begin(),a,1);
        if(a!=b){auto c=from(l,0);attempt(make_tape(c),c,-2);}
        int t=a+b;a=b;b=t;
    }
    if(argc<2)return 0;
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);
        attempt(Tape::load(p),read(p),i,file(p+".block"));
    }
}
