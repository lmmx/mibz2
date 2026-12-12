#include <utility>
#include "run.hpp"
#include <time.h>
#include <cstdlib>
namespace actions {
static Compiler compiler;
static Compiled books[6];
static Dictionary dict[6];
static Codes codes[6];
static Transfer packet[900200];
static Cut cuts[900200];
static U timing[8];
static B raw[900200];
static int mode;
static U mark(){
    timespec tp;
    clock_gettime(CLOCK_MONOTONIC,&tp);
    return tp.tv_sec*1000000000ULL+tp.tv_nsec;
}
extern "C" void request(int m,U *res){
    if(!m)std::copy_n(timing,8,res);
    else{mode=m;fill_n(timing,8,U(0));}
}
extern "C" U issue(const B *data,size_t size,int pos,const B *lens,int alpha,
                   int mask,const P *st,int n,uint16_t *syms){
    U a=mark(),design=0;
    for(int i=0;i<6;i++)if(mask>>i&1){
        auto s=mark();
        codes[i].set(lens+258*i,alpha);
        compiler.match(codes[i],mode=='S');
        design+=mark()-s;
        compiler.make(codes[i],books[i],dict[i]);
    }
    U b=mark();
    auto r=scan(data,pos,codes,books,dict,st,n,packet,cuts);
    asm volatile(""::"r"(packet),"r"(cuts):"memory");
    U c=mark();
    if(r.pos<pos||r.pos+80>int64_t(size)*8)abort();
    U e=c;
    if(mode!='M'){
        int k=recover(dict,packet,cuts,r.jobs,raw);
        if(k!=r.words)abort();
        e=mark();
        std::copy_n(raw,r.words,syms);
    } else syms[0]=r.words,syms[1]=r.words>>16;
    asm volatile(""::"r"(syms):"memory");
    U f=mark();
    timing[0]+=design;
    timing[1]+=b-a-design;
    timing[2]+=c-b;
    timing[3]+=e-c;
    timing[4]+=f-e;
    timing[5]+=r.words;
    timing[6]+=r.packets;
    timing[7]+=r.jobs;
    return (U(r.pos)<<32)+U(mode=='M'?2:r.words);
}
} // namespace actions
