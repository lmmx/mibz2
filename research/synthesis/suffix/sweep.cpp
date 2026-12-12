#include "sweep.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace suffix;
int trials=0,levels=0,accepted=0;
void attempt(const Tape&t,const Column& c,int id=-1,const Bytes& ref={}){
    ColumnWord u=ColumnWord::source(t);Book book;
    Dense d(c);++trials;
    for(int l=0;u.n>1&&l<64;l++){
        int n=u.n;
        bool rev=l>0&&2*u.asc()>n;
        if(rev)u.mirror();
        Level s(u,book);s.run();auto& v=s.v;
        u.audit(v,book);++levels;
        auto b=s.b;
        if(id>=0)std::cout<<id<<','<<l<<','<<rev<<','<<c.n<<','<<n<<','<<u.runs.size()<<','<<u.value.size()<<','<<b.step<<','<<b.forward<<','<<b.publish<<','<<b.terminal<<','<<b.queued<<','<<b.peak<<','<<b.distinct<<','<<b.created<<','<<b.largest<<','<<b.heads<<','<<b.transposed<<','<<b.reads<<','<<v.runs.size()<<','<<v.value.size()<<','<<b.fixed<<'\n';
        u=std::move(v);
        if(n==u.n)break;
    }
    if(u.n>1){assert(d.period<c.n&&id<0);return;}
    ++accepted;assert(c.n==d.period);
    Bytes x;book.spell(u.value.at(0),x);
    std::rotate(x.begin(),x.begin()+u.offset,x.end());
    assert(int(x.size())==c.n);Bytes z;
    int last=-1,k=0,i=t.p;
    for(int a:x){
        assert(d.f[i]==a);i=d.psi[i];
        if(k==4){z.insert(z.end(),a,Byte(last));last=-1;k=0;}
        else{k=a==last?k+1:1;last=a;z.push_back(Byte(a));}
    }
    if(id>=0)assert(k!=4&&z.size()+4==ref.size()&&std::equal(z.begin(),z.end(),ref.begin()+4)&&crc(z)==t.crc);
}
int main(int argc,char** argv){
    synthetic([](const Column&c){attempt(make_tape(c),c);});
    std::mt19937 gen(1073);
    for(int j=0;j<2000;j++){
        Bytes x;
        for(int k=1+gen()%30;k;k--)x.insert(x.end(),1+gen()%20,Byte(gen()%(1+j%26)));
        auto c=from(x,gen()%x.size());attempt(make_tape(c),c);
    }
    std::cerr<<trials<<" marked inputs "<<levels<<" levels "<<accepted<<" full laps\n";
    if(argc<2)return 0;
    std::cout<<"block,level,rev,n,size,runs,abc,step,forward,publish,terminal,queued,peak,distinct,rules,maxword,heads,zip,reads,newruns,newabc,fixed\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);attempt(Tape::load(p),read(p),i,file(p+".block"));
    }
}
