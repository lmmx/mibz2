#include "flow.hpp"
#include <random>
using namespace anonq;
void synthetic(const Column& c,int k,int& n,int& valid){
    // Synthetic *only*. Encode a general column into a valid MTF/RLE2 tape.
    Tape t;t.p=c.primary;
    for(auto r:c.runs)t.alphabet.push_back(r.symbol);
    std::sort(t.alphabet.begin(),t.alphabet.end());
    t.alphabet.erase(std::unique(t.alphabet.begin(),t.alphabet.end()),t.alphabet.end());
    auto a=t.alphabet;
    for(auto r:c.runs){
        auto i=std::find(a.begin(),a.end(),r.symbol);
        int x=i-a.begin();
        if(x){t.a.push_back(x+1);std::rotate(a.begin(),i,i+1);}
        for(int h=r.len-(x!=0);h;h=(h-1)>>1)t.a.push_back((h-1)&1);
    }
    t.a.push_back(int(a.size())+1);
    Sizes s;Layout l(t,k,s);l.audit(c);
    Flow f(l,s);Bytes y;
    auto z=Dense(c);auto w=z.scalar(c.primary);
    bool ok=f.write(y);
    assert(ok==(z.period==c.n&&w.has_value()));
    ++n;
    if(ok){assert(y==*w);++valid;}
}
int main(int argc,char** argv){
    int n=0,ok=0;
    diag::synthetic([&](const Column& c){
        for(int k:{1,4,17})synthetic(c,k,n,ok);
    });
    std::cerr<<"tiny "<<n<<" accepted "<<ok<<"\n";
    if(argc==1)return 0;
    std::cout<<"block,k,n,alpha,symbols,runs,rods,m,chunks,ports,live,large,maxwidth,maxq,over,low,look,redo,local_moves,erase_moves,carry,arcs,clips,units,joins,decoded,crc\n";
    for(int i=0;i<(argc==2?431:std::atoi(argv[2]));i++){
        auto p=stem(argv[1],i);
        auto t=Tape::load(p);
        auto ref=file(p+".block");
        auto c=read(p);
        assert(t.p==c.primary&&t.crc==c.crc);
        for(int k:{256,1024,4096}){
            Sizes s;Layout l(t,k,s);l.audit(c);
            Flow f(l,s);Bytes y;
            assert(f.write(y));
            assert(ref.size()==y.size()+4&&std::equal(y.begin(),y.end(),ref.begin()+4)&&crc(y)==t.crc);
            std::cout<<i<<','<<k<<','<<l.n<<','<<t.alphabet.size()<<','<<t.a.size()-1<<','<<s.runs<<','<<s.rods<<','<<l.m<<','<<s.chunks<<','<<s.slots<<','<<s.live<<','<<s.large<<','<<s.maxwidth<<','<<s.maxq<<','<<s.over<<','<<s.saved<<','<<s.look<<','<<s.redo<<','<<s.serial<<','<<s.resolve<<','<<s.last<<','<<s.arcs<<','<<s.clips<<','<<s.units<<','<<s.joins<<','<<y.size()<<','<<t.crc<<'\n';
        }
    }
}
