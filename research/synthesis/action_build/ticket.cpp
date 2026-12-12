// Trusted full-pin environment; the reader can supply a partial slice.
// The scanner and workers never share pointers to source or table state.
#include <memory>
#include "bounded.hpp"
namespace actions {
struct Header {
    Pair magic,mask;
    P packets,jobs,words;
    P idx[6];
};
struct Wire {
    B base[256],bank[256],list[256];
    int n;
    P padding;
};
// Use byte copies at the language boundary. All active books have a complete
// dictionary. The ordinary reader retains its own original slot allocation.
struct Writer {
    Compiler c;
    Compiled t[6];
    Codes codes[6];
    Dictionary d[6];
    Cut cuts[900200];
};
struct Read {
    Dictionary d[6];
};
static thread_local std::unique_ptr<Writer> writer;
static thread_local std::unique_ptr<Read> reader;
static_assert(sizeof(Header)==40 && sizeof(Wire)==776 && sizeof(Transfer)==16 && sizeof(Cut)==8);
extern "C" U post(const B *data,size_t size,P pos,const B *lens,P alpha,P used,
                  const P *st,int n,Pair *syms,size_t capacity) {
    if(pos<32||alpha>255||n<1||n>18002||size_t(pos)+128>size*8||
        (uintptr_t(syms)&7)||capacity<900100)return 0;
    if(!writer)writer=std::make_unique<Writer>();
    auto &w=*writer;
    B *buf=reinterpret_cast<B*>(syms);
    Header h={0xffff,Pair(used),0,0,0,{}};
    P offset=sizeof h;
    for(int i=0;i<6;i++)if(used>>i&1){
        auto &d=w.d[i];
        auto &code=w.codes[i];
        auto l=lens+258*i;
        int sum=1<<20;
        for(P j=0;j<alpha;j++)sum-=1<<(20-l[j]);
        if(sum)return 0;
        code.set(l,alpha);
        w.c.match(code,false);
        w.c.make(code,w.t[i],d);
        h.idx[i]=offset;
        Wire *v=reinterpret_cast<Wire*>(buf+offset);
        memcpy(v->base,d.base,256);memcpy(v->bank,d.bank,256);memcpy(v->list,d.list,256);
        v->n=d.n;v->padding=0;
        offset+=sizeof(Wire);
        memcpy(buf+offset,d.words,d.n*2048);
        offset+=d.n*2048;
    }
    auto *pk=reinterpret_cast<Transfer*>(buf+offset);
    auto r=scan(data,pos,w.codes,w.t,w.d,st,n,pk,w.cuts,data+size,(2*capacity-offset)/sizeof(Transfer));
    if(r.words<1)return 0;
    h.packets=r.packets;h.jobs=r.jobs;h.words=r.words;
    offset+=sizeof(Transfer)*h.packets;
    P bytes=offset+sizeof(Cut)*h.jobs;
    if(max(bytes,2*h.words)+h.words+64>2*capacity)return 0;
    memcpy(buf+offset,w.cuts,sizeof(Cut)*h.jobs);
    memcpy(buf,&h,sizeof h);
    return (U(r.pos)<<32) | (bytes>>1);
}
extern "C" P deliver(Pair *syms,P size,size_t capacity){
    if(!reader)reader=std::make_unique<Read>();
    Dictionary *d=reader->d;
    B *buf=reinterpret_cast<B*>(syms);
    Header h;
    memcpy(&h,buf,sizeof h);
    if(h.magic!=0xffff||max(2*size,h.words*2)+h.words+64>capacity*2)__builtin_trap();
    P offset=sizeof h;
    for(int i=0;i<6;i++)if(h.mask>>i&1){
        auto &x=d[i];
        if(offset!=h.idx[i])__builtin_trap();
        Wire *v=reinterpret_cast<Wire*>(buf+offset);
        memcpy(x.base,v->base,256);memcpy(x.bank,v->bank,256);memcpy(x.list,v->list,256);
        x.n=v->n;
        offset+=sizeof(Wire);
        memcpy(x.words,buf+offset,2048*x.n);
        offset+=2048*x.n;
    }
    auto *p=reinterpret_cast<Transfer*>(buf+offset);
    auto *c=reinterpret_cast<Cut*>(p+h.packets);
    if(offset+h.packets*sizeof(Transfer)+h.jobs*sizeof(Cut)!=size*2)__builtin_trap();
    auto *dst=buf+2*max(size,h.words);
    int words=recover(d,p,c,h.jobs,dst);
    if(words!=int(h.words))__builtin_trap();
    std::copy_n(dst,h.words,syms);
    return words;
}
} // namespace actions
