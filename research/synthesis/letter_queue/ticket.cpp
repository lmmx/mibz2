// Job producer and worker. Trusted checked full stream, possibly in partial views.
// Input and output are owned by the ordinary production reader.
#include "letter.hpp"
using namespace arrive;
static thread_local Book books[6];
static thread_local Alphabet letters[6];
static thread_local Stretch runs[18002];
struct HeaderJob {
    uint16_t magic, groups;
    P alpha, used, n, pos, masks, words, payload;
};
static_assert(sizeof(HeaderJob) == 32);
static inline size_t mask_at(P alpha,P n){
    return (sizeof(HeaderJob)+6*alpha+n+7) & ~size_t(7);
}
extern "C" U post(const Byte *data, size_t size, P pos, const Byte *lens, P alpha, P used,
                  const uint32_t *st, int n, uint16_t *syms, size_t capacity) {
    if (pos<32 || alpha>256 || n<1 || n>18002 || size_t(pos)+128>size*8 ||
        (uintptr_t(syms) & 7)) return 0;
    Byte *buf = reinterpret_cast<Byte*>(syms);
    V l(alpha);
    for(int i=0; i<6; i++) if(used >> i & 1) {
        copy_n(lens+258*i,alpha,l.begin());
        int remains=1<<20;
        for(int d:l) remains-=1<<(20-d);
        if(remains) return 0;
        books[i].build(l);
    }
    for(int i=0; i<n; i++)
        runs[i]={int(st[i]&7),int(st[i]>>8)*50};
    P start=mask_at(alpha,n);
    if (2*capacity < start+8) return 0;
    U *m=reinterpret_cast<U*>(buf+start);
    U *limit=m+((2*capacity-start)/8);
    auto z=read_bounded(data,pos,books,runs,n,m,data+size,limit);
    if(!z.finish || z.at<int(pos) || z.at+64>I(size)*8) return 0;
    P masks=z.finish-m;
    P off=(pos>>3)-4;
    P bytes=(z.at+7)/8+8-off;
    P total=(start+8*masks+bytes+1)&~1u;
    P count=z.words;
    if(max(total,count*2)+count+32>2*capacity)return 0;
    HeaderJob head={0xffff,6,alpha,used,P(n),pos-8*off,masks,count,bytes};
    memcpy(buf,&head,sizeof head);
    for(P j=0;j<6;j++) memcpy(buf+sizeof(head)+alpha*j,lens+258*j,alpha);
    Byte *sel = buf+sizeof(head)+6*alpha;
    for(int i=0;i<n;i++) sel[i]=st[i]&7;
    fill(sel+n, buf+start, 0);
    buf[total-1]=0;
    memcpy(buf+start+8*masks,data+off,bytes);
    return (U(z.at)<<32) | (total/2);
}
extern "C" P deliver(uint16_t *syms,P size,size_t capacity) {
    Byte *buf=reinterpret_cast<Byte*>(syms);
    HeaderJob head;
    memcpy(&head, buf, sizeof head);
    if (head.magic != 0xffff || head.groups!=6) abort();
    P alpha=head.alpha;
    P start=mask_at(alpha,head.n);
    if(start+8*head.masks+head.payload>size*2 ||
       max(size,head.words)*2+head.words+32>2*capacity) abort();
    for(int i=0;i<6;i++) if(head.used >> i & 1)
        letters[i].build(buf+sizeof(head)+alpha*i,alpha,true);
    Byte *sel=buf+sizeof(head)+6*alpha;
    for(P i=0;i<head.n;i++) runs[i].book=sel[i];
    U *m=reinterpret_cast<U*>(buf+start);
    Byte *raw=buf+2*max(size,head.words);
    auto *last=recover<'B'>(buf+start+8*head.masks,head.pos,letters,runs,m,m+head.masks,raw);
    if(last!=raw+head.words)abort();
    copy_n(raw,head.words,syms);
    return head.words;
}
