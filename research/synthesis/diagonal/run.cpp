#include "test.hpp"
#include "evaluate.hpp"
using namespace diag;
int main(int argc,char** argv) {
    int total=0,admit=0,possible=0;
    synthetic([&](const Column& c) {
        Dense d(c);
        auto want=d.scalar(c.primary);
        for (int k:{1,2,4,8,16,32,64}) {
            ++total;
            Bytes out;
            Audit b;
            bool ok=attempt(c,k,out,b);
            bool eligible=d.period==c.n && c.n>1 && want.has_value();
            possible+=eligible;
            if (ok) {++admit;assert(eligible && *want==out);}
            assert(eligible==ok);
        }
    });
    std::cerr<<"synthetic "<<total<<" eligible "<<possible<<" admitted "<<admit<<'\n';
    if (argc<2) return 0;
    std::cout<<"block,n,r,admit,m,ports,longPieces,events,steps,spans,longBytes,shortBytes,maxShort,maxLong,live,decoded,crc\n";
    for (int i=0;i<431;++i) {
        auto name=stem(argv[1],i);
        Column c=read(name);
        Bytes out;
        Audit b;
        bool ok=attempt(c,16,out,b);
        if (!ok) {assert(c.n==1);out=*Dense(c).scalar(c.primary);}
        auto ref=file(name+".block");
        assert(out.size()+4==ref.size() && std::equal(out.begin(),out.end(),ref.begin()+4) && crc(out)==c.crc);
        std::cout<<i<<','<<c.n<<','<<c.runs.size()<<','<<ok<<','<<b.m<<','<<b.ports<<','<<b.longPieces<<','<<b.events<<','<<b.steps<<','<<b.spans<<','<<b.longBytes<<','<<b.shortBytes<<','<<b.maxShort<<','<<b.maxLong<<','<<b.live<<','<<out.size()<<','<<c.crc<<'\n';
    }
}
