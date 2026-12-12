#include "clocks.hpp"
using namespace ticks;
using std::cout;
template<int B> void test(int i,Block& b){
    for(int j=0;j<4;j++) {
        Program p;p.scan<B>(b,b.pos.front(),j);
        p.verify(b);auto& a=p.s;
        cout<<i<<","<<B<<","<<j<<","<<a.groups<<","<<a.keys<<","<<a.reads<<","<<a.wide<<","<<a.joins<<","<<a.batches<<","<<a.bits<<","<<a.ones<<","<<a.scalar<<","<<a.slack<<","<<a.visits<<","<<a.descents<<","<<a.ambiguous<<","<<a.gated<<","<<a.terminal<<","<<a.cert<<","<<a.certbits<<","<<a.all<<","<<a.whole<<","<<a.split<<","<<a.partials<<"\n";
    }
}
int main(int argc,char**argv){
    if(argc<2)return 1;
    cout<<"block,B,policy,groups,keys,reads,wide,joins,batches,bits,ones,scalar,slack,visits,descents,ambiguous,gated,terminal,cert,certbits,all,whole,split,partials\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        Block b(argv[1],i);b.b.resize(b.b.size()+128);
        test<4>(i,b);test<8>(i,b);test<16>(i,b);
    }
}
