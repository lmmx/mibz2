#include "zero.hpp"
using namespace zero;
using std::cout;
template<int B> void test(Block& b,int i){
    Scanner s;
    s.run<B>(b,b.pos.front());s.verify(b);
    auto& a=s.a;
    cout<<i<<","<<B<<","<<a.selectors<<","<<a.groups<<","<<a.strings<<","<<a.blocks<<","<<a.bits<<","<<a.work<<","<<a.scalar<<","<<a.starts<<","<<a.cross<<","<<a.splits<<","<<a.maxgap<<","<<a.big<<","<<a.big_mass<<","<<a.blanks<<","<<a.parts<<","<<a.joins<<","<<a.down<<","<<a.masks<<","<<a.tracked<<","<<a.over<<"\n";
}
int main(int argc,char**argv){
    if(argc<2)return 1;
    cout<<"block,B,selectors,tables,runs,batches,bits,work,endtests,starts,cross,splits,maxgap,big,bigmass,blank,parts,up,down,masks,tracked,over\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        Block b(argv[1],i);
        b.b.resize(b.b.size()+128,0);
        test<2>(b,i);test<4>(b,i);test<8>(b,i);test<16>(b,i);
    }
}
