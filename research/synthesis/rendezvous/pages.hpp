#pragma once
#include "../recency/local.hpp"
namespace pages {
using namespace recency;
using U=uint32_t;
using H=uint16_t;
struct Pair {alignas(32) Byte mask[32];};
inline Pair prepare(int x,int y){
    std::array<Byte,32> p;std::iota(p.begin(),p.end(),0);
    std::rotate(p.begin(),p.begin()+x,p.begin()+x+1);
    std::rotate(p.begin(),p.begin()+y,p.begin()+y+1);
    Pair b;
    for(int j=0;j<32;j++)b.mask[j]=(p[j]&15)|(((p[j]^j)&16)<<3);
    return b;
}
inline const auto shifts=[](){
    std::array<Pair,1024> out;
    for(int x=0;x<32;x++)for(int y=0;y<32;y++)out[32*x+y]=prepare(x,y);
    return out;
}();
inline __m256i apply(__m256i x,__m256i m){
    auto z=_mm256_permute2x128_si256(x,x,1);
    return _mm256_or_si256(_mm256_shuffle_epi8(x,m),
             _mm256_shuffle_epi8(z,_mm256_xor_si256(m,_mm256_set1_epi8(-128))));
}
inline __m256i rd(const Byte* p){return _mm256_loadu_si256((const __m256i*)p);}
inline void wr(Byte* p,__m256i x){_mm256_storeu_si256((__m256i*)p,x);}
inline void emit(H*p,U x){
    __m256i a=_mm256_setr_epi16(0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15);
    _mm256_storeu_si256((__m256i*)p,_mm256_add_epi16(a,_mm256_set1_epi16(x)));
}
struct Node {
    U l,f;
    U ca;
};
struct Report{
    U live=0,hot=0,wide=0,deep=0,flush=0,closed=0,raw=0,heavy=0;
};
struct Page{
    Byte letter; H used;
};
template<U P=256,bool original=false> struct Scan{
    static_assert(P>=16&&P<=256&&(P&(P-1))==0);
    vector<H> chron;
    vector<U> epochs;
    vector<Page> shelf;
    vector<Node> nodes;
    std::array<U,256> thin,total,wide;
    alignas(32) std::array<Byte,256> id,offset;
    U m,block,mark,p,hrow;
    Report r;
    void init(const Tape&t,U space){
        m=block=hrow=0;p=mark=t.p;r={};
        if(chron.size()<space+16)chron.resize(space+16);
        epochs.clear();shelf.clear();nodes.clear();thin={};wide={};
        std::iota(id.begin(),id.end(),0);
        std::copy(t.alphabet.begin(),t.alphabet.end(),id.begin());
        offset={};
        if(!original){
            std::swap(offset,id);shelf.resize(256/P);
        }
    }
    bool active(int i)const{return original?offset[i]!=0:id[i]!=0;}
    U slot(int i)const{return U(id[i])*256+offset[i];}
    U page(int i)const{return block+slot(i)/P;}
    U used(int i)const{return original?offset[i]:(offset[i]&(P-1))+1;}
    Byte label(int i)const{return original?id[i]:offset[i];}
    // The caller guarantees that i contains a nonempty page.
    void close(int i){
        auto &a=shelf[page(i)];
        a.used=used(i);
        thin[a.letter]+=a.used;
        id[i]=original?a.letter:0;
        offset[i]=original?0:a.letter;
    }
    void flush(){
        for(int z=0;z<256;z++)if(active(z))close(z);
        epochs.push_back(m);block=shelf.size();
    }
    void append(int i,U w){
        if(!active(i)||(original?offset[i]>=240:used(i)+w>P)){
            if(active(i))close(i);
            if(shelf.size()==block+65536/P){
                flush();
                if(!original)shelf.resize(block+256/P);
            }
            U begin=(shelf.size()-block)*P;
            shelf.push_back({label(i),0});
            id[i]=begin>>8;offset[i]=Byte(begin+w-U(!original));
            emit(chron.data()+m,begin);
        }else{
            emit(chron.data()+m,slot(i)+U(!original));offset[i]+=w;
        }
        m+=w;
    }
    void strip(int i,U w){
        U b=active(i)?shelf[page(i)].letter:label(i);
        nodes.push_back({m+hrow,thin[b]+(active(i)?used(i):0)+wide[b],(w<<8)|b});
        hrow+=w;wide[b]+=w;
    }
    void one(int i,U w){
        if(w<=16){
            append(i,w);
        }else{
            auto x=m+hrow;
            if(p-x>=w){
                strip(i,w);
                if(x<p)mark=p-hrow;
            }else{
                if(p>x)strip(i,p-x);
                mark=m;append(i,1);
                if(p+1<x+w)strip(i,x+w-1-p);
            }
        }
    }
    void solo(int rank,U w){
        if(rank>=32){
            {
                auto s=id[rank],t=offset[rank];
                std::memmove(id.data()+1,id.data(),rank);
                std::memmove(offset.data()+1,offset.data(),rank);
                id[0]=s;offset[0]=t;
            }
        }else{
            auto mask=rd(shifts[32*rank].mask);
            wr(id.data(),apply(rd(id.data()),mask));
            wr(offset.data(),apply(rd(offset.data()),mask));
        }
        one(0,w);
    }
    template<bool Meter> __attribute__((noinline)) void run(const Tape&t,const Raw&a){
        init(t,a.n);
        size_t j=0,n=a.rank.size();
        if(!a.rank[0]){solo(0,a.width[0]);j=1;}
        while(j+1<n){
            __m256i lab=rd(id.data()),num=rd(offset.data());
            bool fast=false;
            while(j+1<n){
                int x=a.rank[j],y=a.rank[j+1];
                if((x|y)>=32)break;
                auto k=rd(shifts[(x<<5)|y].mask);
                lab=apply(lab,k);num=apply(num,k);
                U v=_mm256_extract_epi16(num,0);
                U w=a.width[j],u=a.width[j+1];
                auto tags=_mm256_unpacklo_epi8(num,lab);
                U codes=_mm256_extract_epi32(tags,0);
                bool full;
                if constexpr(original){
                    full=((v&255)-1)>=239||((v>>8)-1)>=239;
                }else{
                    full=(codes>>24)==0||!(codes&0xff00)||
                         (v%P+u>=P)||((v>>8)%P+w>=P);
                }
                if(w>16||u>16||full){fast=true;break;}
                auto inc=_mm256_zextsi128_si256(_mm_cvtsi32_si128((w<<8)|u));
                num=_mm256_add_epi8(num,inc);
                emit(chron.data()+m,(codes>>16)+U(!original));
                emit(chron.data()+m+w,codes+U(!original));
                m+=w+u;j+=2;
                if constexpr(Meter)r.hot+=2;
            }
            wr(id.data(),lab);wr(offset.data(),num);
            if(fast){
                one(1,a.width[j]);one(0,a.width[j+1]);
                if constexpr(Meter){
                    if(a.width[j]>16||a.width[j+1]>16)r.wide+=2;else r.flush+=2;
                }
                j+=2;
            }else if(j+1<n){
                if constexpr(Meter)r.deep++;
                solo(a.rank[j],a.width[j]);++j;
            }
        }
        if(j<n)solo(a.rank[j],a.width[j]);
        flush();
        for(int i=0;i<256;i++)total[i]=thin[i]+wide[i];
        if constexpr(Meter){
            r.live=m;r.closed=shelf.size();r.raw=n;r.heavy=nodes.size();
        }
    }
    vector<U> bind()const{
        // Map T in increasing F order to physical addresses, for checking.
        std::array<U,256> base{};
        for(int c=1;c<256;c++)base[c]=base[c-1]+thin[c-1];
        vector<U> b(m);
        for(U i=0;i<shelf.size();i++){
            const auto &s=shelf[i];
            for(U k=0;k<s.used;k++)b[base[s.letter]++]=i*P+k;
        }
        return b;
    }
    U at(U i)const{
        return chron[i]+65536*(std::upper_bound(epochs.begin(),epochs.end(),i)-epochs.begin());
    }
};
} // pages
