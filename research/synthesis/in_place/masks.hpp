#pragma once
#include "../directors/entry.hpp"
namespace shuffle_group{
using namespace direct;
using std::min;
constexpr int lpos(int j){return j+j/3;}
struct Duo{__m128i a,b;};
constexpr int N=12*12*27;
struct Maps{
    alignas(64) Duo low[N];
    Maps(){
        for(int i=0;i<N;i++){
            int a=i/(12*27),b=(i/27)%12,c=i%27;
            if((!c&&(a||b))||(!b&&a))continue;
            int p[27];std::iota(p,p+27,0);
            alignas(16) B x[16],y[16];
            std::memset(x,0x80,16);std::memset(y,0x80,16);
            int t=0;
            for(int j:{a,b,c})if(j){
                // The value being closed is from the low alphabet.
                assert(p[0]<12);
                x[3+4*t++]=lpos(p[0]);
                std::rotate(p,p+j,p+j+1);
            }
            // At most the front of each half changes sides.
            for(int j=0;j<12;j++){
                if(p[j]<12)x[lpos(j)]=lpos(p[j]);
                else{assert(j==0);y[15]=p[j]-12;}
            }
            for(int j=12;j<27;j++){
                if(p[j]>=12)y[j-12]=p[j]-12;
                else{assert(j==12);x[15]=lpos(p[j]);}
            }
            low[i]={_mm_load_si128((__m128i*)x),_mm_load_si128((__m128i*)y)};
        }
    }
};
extern const Maps book;
struct Row{
    __m128i a,b;
    B tail[256]{};
    void init(const B* alpha,int n){
        alignas(16) B l[16]{},h[16]{};
        for(int i=0;i<min(12,n);i++)l[lpos(i)]=alpha[i];
        for(int i=12;i<min(27,n);i++)h[i-12]=alpha[i];
        if(n>27)std::memcpy(tail,alpha+27,n-27);
        a=_mm_load_si128((__m128i*)l);b=_mm_load_si128((__m128i*)h);
    }
    inline __m128i apply(unsigned key){
        auto v=book.low[key];
        auto l=_mm_shuffle_epi8(a,v.a),h=_mm_shuffle_epi8(b,v.b);
        a=_mm_or_si128(l,_mm_srli_si128(h,15));
        b=_mm_or_si128(h,_mm_srli_si128(l,15));
        return l;
    }
    inline D front()const{return _mm_extract_epi8(a,0);}
    __attribute__((noinline)) void outside(unsigned r){
        B t=tail[r-27];
        std::memmove(tail+1,tail,r-27);tail[0]=_mm_extract_epi8(b,14);
        apply(26);a=_mm_insert_epi8(a,t,0);
    }
    inline void single(unsigned r){if(r>=27)outside(r);else apply(r);}
    Bytes snapshot(int n)const{
        alignas(16) B l[16],h[16];
        _mm_store_si128((__m128i*)l,a);_mm_store_si128((__m128i*)h,b);
        Bytes result;
        for(int i=0;i<n;i++)result.push_back(i<12?l[lpos(i)]:(i<27?h[i-12]:tail[i-27]));
        return result;
    }
};
inline unsigned key(unsigned first,unsigned second,unsigned third){
    return (first*12+second)*27+third;
}
struct Element{
    unsigned m[3]{},width[4]{1,1,1,1};
    unsigned bits=0,count=0,h=0;
    bool accept(unsigned s,unsigned depth){
        if(s>=2){
            if(s-1>=27||(h&&m[h-1]>=12))return false;
            m[h++]=s-1;
        }else width[h]=digit(width[h],s+1);
        bits+=depth;count++;return true;
    }
    U data()const{
        unsigned k=h==0?0:(h==1?m[0]:(h==2?key(0,m[0],m[1]):key(m[0],m[1],m[2])));
        assert(count<=3&&h<=count&&k<N&&bits<=15&&width[0]<=15);
        return U(bits)|(U(count)<<4)|(U(h)<<6)|(U(width[0]-1)<<8)|(U(k)<<12)|
               (U(width[1])<<32)|(U(h?width[h]:0)<<40);
    }
};
struct Writing{
    Row row;
    D *p;
    D width=1;
    void init(const Bytes&alpha,D* output){row.init(alpha.data(),alpha.size());p=output;}
    inline void single(unsigned s){
        if(s<2){width=digit(width,s+1);return;}
        *p++=width|(row.front()<<24);width=1;row.single(s-1);
    }
    inline void put(U v){
        unsigned h=(v>>6)&3;
        D z=digit(width,(v>>8)&15);
        auto words=row.apply((v>>12)&4095);
        D next=v>>40;
        width=next?next:z;
        auto widths=_mm_cvtsi64_si128((v&0xff00000000ull)|z);
        widths=_mm_insert_epi32(widths,1,2);
        auto q=_mm_or_si128(widths,_mm_and_si128(words,_mm_set1_epi32(int(0xff000000u))));
        _mm_storeu_si128((__m128i*)p,q);
        p+=h;
    }
    inline std::pair<D*,D*> finish(D*start){
        *p++=width|(row.front()<<24);
        (*start)--;
        return {start+((*start&0x00ffffff)==0),p};
    }
};
}
