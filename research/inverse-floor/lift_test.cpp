#include "lift.hpp"
#include <random>
using namespace lift;
template<u K>
void test(){
    auto&t=table<K>;using C=Channels<K>;using S=typename C::States;
    std::mt19937 r(0x19c804);
    u recover=0,positions=0;wide chars=0;
    for(u m=0;m<90000;m++){
        u length=m<65536?m&255:r()%19;
        b a=m<65536?b(m>>8):b(r());
        u start=r()%(C::limit-512),dest=r()%(C::limit-512);
        S state{};for(u i=0;i<K;i++)state.z[i]=_mm_set_epi32(int(r()),int(r()),int(r()),int(r()));
        S before=state;
        Bytes raw;
        t.letter(state,start,a,length);
        raw.insert(raw.end(),length,a);
        if(m>=65536){
            u extra=r()%48;
            while(extra--){
                b v=r()%5==0?0:b(r());
                t.letter(state,start+raw.size(),v,1);raw.push_back(v);
            }
        }
        auto delta=C::diff(state,before);
        auto c=t.norm(delta,start);
        S elsewhere{};t.add(elsewhere,dest,c);
        assert(t.norm(elsewhere,dest)==c);
        S front{};t.add(front,0,c);
        u crc=~0u,net=0;
        for(auto p=raw.rbegin();p!=raw.rend();p++){crc=feed(crc,*p);net=feed(net,*p);}
        assert(C::unseeded(c)==net&&t.end(front,raw.size())==~crc);
        if(raw.size()<=C::max_word){
            auto word=C::unpack(c);
            for(u i=0;i<word.size();i++)assert(word[i]==(i<raw.size()?raw[i]:0));
            recover++;
        }
        positions++;chars+=raw.size();
    }
    std::cout<<"channels "<<K<<" effects "<<positions<<" bytes "<<chars
        <<" direct "<<recover<<" table "<<sizeof(t)<<"\n";
}
int main(){test<1>();test<2>();test<4>();}
