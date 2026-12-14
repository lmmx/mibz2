#include <algorithm>
#include <cassert>
#include <cstdint>
#include <iostream>
#include <numeric>
#include <random>
#include <vector>
using U=std::uint32_t;constexpr U tag=1u<<31;
struct BlockIR{U m,bits,mask,anchors[16];U* e;std::uint16_t* half;U* exceptions;};
#include "direct.inc"
void check(U n,bool shuffled,U capacity) {
    std::vector<U> targets(n),edge(n),extra(32769,0xdeadbeef),free(65535);
    std::vector<Half> cells(8*((n+6)/7)+1,0xbeef),index((n+6)/7);
    std::vector<Pending> pending(65535);
    std::vector<Band> bands;
    for(U x=0;x<n;++x){targets[x]=(x+1)%n;bands.push_back({x,1,x%7});}
    if(shuffled){std::mt19937 rng(123);std::shuffle(bands.begin(),bands.end(),rng);}
    BlockIR b{n,16,65535,{},edge.data(),cells.data(),extra.data()};
    for(U j=0;j<16;++j)b.anchors[j]=j*n/16;
    Formation f{bands.data(),targets.data(),n,7,index.data(),pending.data(),free.data(),65535,capacity,0,0,0,0,0,0};
    bool ok=direct_form(&b,&f);
    assert(extra[32768]==0xdeadbeef && cells.back()==0xbeef);
    if(n==40000){assert(!ok && f.used==capacity);return;}
    assert(ok && f.complete==(n+6)/7);
    for(U x=0;x<n;++x)assert(fetch(b,physical(x))==((x%7)<<b.bits|physical(targets[x])));
    for(U a:b.anchors){assert(cells[a]>=32768);extra[cells[a]&32767]|=tag;assert(fetch(b,a)&tag);extra[cells[a]&32767]&=~tag;}
}
int main(){for(U n=16;n<400;++n){check(n,false,32768);check(n,true,32768);}check(40000,false,32768);check(40000,true,32767);std::cout<<"768 seam/order cases and two escape-limit cases passed\n";}
