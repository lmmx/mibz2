#include "program.hpp"
using namespace rest;
using std::cout;
int main(int argc,char**argv) {
    if(argc<2)return 1;
    cout<<"block,k,merged,visits,arrivals,departures,names,nonempty,singletons,fullbank,increment,bank,active,packed,bits,bytes\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        std::string path=stem(argv[1],i);
        auto x=diag::read(path);
        Order a;a.load(x);auto ref=diag::file(path+".block");
        for(int k:{1,2,4,8,16}) {
            Builder u(a);u.build(false,k);
            Residual r(u,k);r.build();
            for(int share:{0,1}){
                Program p;p.build(r,share);
                rest::Reader z;z.checked(p,x.crc,ref);z.links(r);
                cout<<i<<","<<k<<","<<share<<","<<p.arrivals.size()<<","<<p.sources<<","<<p.departures.size()<<","<<p.book.size()<<","<<p.distinct<<","<<p.private_count<<","<<r.q.span<<","<<p.increment<<","<<p.used<<","<<p.local<<","<<z.packed<<","<<z.bits<<","<<z.answer.size()<<"\n";
            }
        }
    }
}
