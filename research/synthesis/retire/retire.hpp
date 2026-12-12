#pragma once
#include "../lengths/decode.hpp"
namespace debit {
using namespace codeword;
using U=uint32_t;
using D=uint64_t;
constexpr int nil=-1;
struct Cost {
    D calls=0,opens=0,pos=0,volume=0,first=0,starts=0;
    D parts=0,debits=0,credits=0,mass=0;
    D local=0,saved=0,visits=0,area=0,retained=0,scanned=0,peek=0;
    int peak=0,high=0,maxopen=0,depth=0;
    D open_debits=0;
};
// The only reference from the pool to a completed donor is a tile
// directory lookup. The audit output is never a copy source.
template<int W> struct Pool {
    static constexpr int none=65535;
    vector<uint16_t> slot,debt;
    vector<std::array<Byte,W>> byte;
    int live=0,head=none,open=0,ref=0,last=-1,end;
    Cost c;
    vector<int> audit;
    Bytes output;
    explicit Pool(int n):slot((n+W-1)/W,none),end(n),audit(slot.size()),output(n){
        assert(n<=900000&&slot.size()<none);
    }
    void open_frame(int credit) {
        assert(credit>=0);
        ++c.opens;
        if(credit){
            ++c.pos;++open;if(last>=0){++ref;++c.local;}
            c.maxopen=std::max(c.maxopen,open);
        }
    }
    void close_frame(int credit){if(credit)--open;}
    void begin(int j) {
        if(last==j)return;
        assert(last<0&&slot[j]==none);last=j;
        if(head==none){
            slot[j]=byte.size();byte.emplace_back();debt.push_back(0);
        }else{
            slot[j]=head;head=debt[head];
        }
        c.peak=std::max(c.peak,++live);
        ref=open;++c.starts;
    }
    void release(int j) {
        assert(slot[j]!=none&&last!=j);
        debt[slot[j]]=head;head=slot[j];slot[j]=none;--live;
    }
    void check(int j) {
        assert(audit[j]>=0);
        if(last==j)assert((audit[j]>0)==(ref>0));
        else {
            assert((slot[j]!=none)==(audit[j]>0));
            if(slot[j]!=none)assert(debt[slot[j]]>0);
        }
    }
    void transfer(int src,int len,int w,bool final,Byte literal=0){
        if(src>=0){++c.calls;if(final)c.volume+=len;}
        else{++c.first;c.mass+=w;}
        while(len){
            int size=std::min(len,1+(end-1)%W);
            if(src>=0)size=std::min(size,1+(src+len-1)%W);
            len-=size;end-=size;
            int j=end/W;
            begin(j);++c.parts;
            auto& cell=byte[slot[j]];
            if(src<0) {
                assert(size==1);
                cell[end%W]=literal;
            }else {
                int y=src+len,h=y/W;
                assert(y>=end+size&&slot[h]!=none&&w>0);
                std::copy_n(byte[slot[h]].begin()+y%W,size,cell.begin()+end%W);
                ++c.debits;audit[h]-=size*w;
                if(final&&(!len||y%W==0)){
                    ++c.visits;
                    if(h==last){assert(ref>0);--ref;++c.local;++c.open_debits;}
                    else {
                        auto& d=debt[slot[h]];assert(d>0);
                        if(!--d)release(h);
                    }
                }
            }
            if(w>1){audit[j]+=size*(w-1);++c.credits;}
            std::copy_n(cell.begin()+end%W,size,output.begin()+end);
            c.high=std::max(c.high,ref);
            if(end%W==0){
                assert(ref>=0&&ref<none);
                last=-1;
                if(!ref)release(j);
                else{debt[slot[j]]=ref;++c.saved;}
            }
            check(j);if(src>=0)check((src+len)/W);
            c.area+=D(size)*live;
            c.retained+=D(size)*(slot.size()-j);
        }
    }
    int bytes()const{
        auto round=[](int n){return (n+63)/64*64;};
        return round(2*slot.size())+round(c.peak*W)+round(c.peak*2);
    }
};
// As in e7a000538.../firstwrite.hpp. A boundary array supplies
// original widths after each individual field has been debited.
struct Strip{
    int from,to,credit,a,start,len;
};
struct Frame {int id,shift,end;};
struct Source {
    int n,primary,id=0;
    vector<Strip> strips;
    vector<int> page;
    void layout(const vector<int>& width,int p){
        primary=p;
        int j=0;
        auto add=[&](int w){
            if(!w)return;
            strips.push_back({j,nil,w,nil,nil,0});j+=w;
        };
        for(int w:width) {
            if(j<=p&&p<j+w){
                int k=p-j;add(k);id=strips.size();add(1);add(w-k-1);
            }else add(w);
        }
        n=j;
        assert(p>=0&&p<n);
        strips.push_back({n,nil,0,nil,nil,0});
        j=0;
        for(int x=0;x<n;x+=16){while(x>=strips[j+1].from)++j;page.push_back(j);}
    }
    int weight(int i)const{return strips[i+1].from-strips[i].from;}
    // Late observation. None of the rank suffixes are inputs to layout.
    void resolve(const Block& b,const Shape& z){
        auto alphabet=b.alpha;
        vector<int> labels;
        std::array<int,256> counts{};
        for(int i=0;i<int(z.width.size());++i){
            int r=z.pending[i].len?z.pending[i].rank(b):z.exact[i];
            int a=alphabet.at(r);counts[a]+=z.width[i];
            std::rotate(alphabet.begin(),alphabet.begin()+r,alphabet.begin()+r+1);
            labels.push_back(a);
        }
        int j=0;
        for(int& x:counts){int w=x;x=j;j+=w;}
        assert(j==n);
        int k=0;
        for(int i=0;i<int(z.width.size());++i){
            int a=labels[i],j=z.width[i];
            while(j){
                auto& e=strips[k];
                int w=weight(k);assert(w<=j);
                e.a=a;e.to=counts[a];counts[a]+=w;j-=w;++k;
            }
        }
        assert(k+1==int(strips.size()));
    }
    template<bool Strict,int W> void write(Pool<W>& q) {
        vector<Frame> stack;
        int x=strips[id].to,w=1;
        q.transfer(nil,1,1,false,strips[id].a);
        assert(weight(id)==1);strips[id].credit=0;
        while(true) {
            int k=page[x>>4];++q.c.peek;
            while(x>=strips[k+1].from){++k;++q.c.scanned;}
            auto& e=strips[k];
            int dx=x-e.from,h=weight(k);
            assert(dx>=0&&dx<h);
            if(!stack.empty()&&(k==id||w>h-dx)){
                auto frame=stack.back();stack.pop_back();
                auto& r=strips[frame.id];r.to=x;r.start=q.end;r.len=frame.end-q.end;
                assert(r.len>0);q.close_frame(r.credit);
                x+=frame.shift;w=stack.empty()?1:weight(stack.back().id);
                continue;
            }
            if(k==id)break;
            if(e.len){
                assert(w<=e.credit);
                e.credit-=w;
                q.transfer(e.start,e.len,w,e.credit==0);
                x=e.to+dx;
            }else{
                assert(e.credit==h&&w<=h);
                e.credit-=w;
                if(h>1&&(!Strict||w<h)){
                    q.open_frame(e.credit);
                    stack.push_back({k,dx,q.end});q.c.depth=std::max(q.c.depth,int(stack.size()));
                    w=h;
                }
                x=e.to;
                q.transfer(nil,1,w,false,e.a);
            }
        }
        assert(stack.empty()&&q.open==0&&q.live==0&&q.end==0);
        for(const auto& e:strips)assert(e.credit==0);
        assert(q.c.mass==unsigned(n)&&q.c.first+1==strips.size()&&q.c.calls>=q.c.pos);
    }
};
}
