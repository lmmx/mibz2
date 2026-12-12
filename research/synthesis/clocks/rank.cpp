#include "../quotient/states.hpp"
#include <iostream>
using namespace acts;
int main(int argc,char**argv){
    if(argc<2)return 1;
    std::cout<<"block,id,bits,endcode,endlen,context,q,q0,q00,q1,q11,q111,q1111,q11111\n";
    for(int i=0;i<431;i++){
        Block b(argv[1],i);
        for(int id:std::set<int>(b.which.begin(),b.which.end())){
            auto& t=b.trees[id];int bits=0;
            b.runs([&](const Tree& r,int j,int k){if(&r==&t)bits+=b.pos[k]-b.pos[j];});
            for(int k=0;k<3;k++) {
                auto z=Trie(t).reduce([&](int s){return k==0?0:s==t.end()?3:k==1?0:std::min(s,2);});
                auto count=[&](int bit,int width) {
                    std::set<int> s;
                    for(int i=0;i<z.size();i++){
                        int j=i;
                        for(int a=0;a<width;a++){j=z.arcs[j][bit];if(j<0)j=z.size()-1;}
                        s.insert(j);
                    }
                    return s.size();
                };
                std::cout<<i<<","<<id<<","<<bits<<","<<t.codes.back()<<","<<t.lengths.back()<<","<<k<<","<<z.size()<<","<<count(0,1)<<","<<count(0,2);
                for(int j=1;j<6;j++)std::cout<<","<<count(1,j);
                std::cout<<"\n";
            }
        }
    }
}
