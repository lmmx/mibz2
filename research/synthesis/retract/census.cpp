#include "../lengths/source.hpp"
using namespace codeword;
int main(int ac,char**av) {
 assert(ac==2);
 std::cout<<"block,body,end,symbols,selectors,unused,ending_remainder,exact_eobs,table,length\n";
 for(int i=0;i<431;i++){
   Block b(av[1],i);int n=b.code.size(),e=b.pos.back(),k=b.which[(n-1)/50];
   int x=0; for(auto&t:b.trees){int d=t.lengths.back(); x+=b.prefix(e-d,d)==t.codes.back();}
   std::cout<<i<<","<<b.pos[0]<<","<<e<<","<<n<<","<<b.which.size()<<","<<int(b.which.size())-(n+49)/50<<","<<1+(n-1)%50<<","<<x<<","<<k<<","<<b.trees[k].lengths.back()<<"\n";
 }
}
