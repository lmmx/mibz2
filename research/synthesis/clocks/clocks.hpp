#pragma once
#include "../zeroes/zero.hpp"
namespace ticks {
using namespace zero;
using std::min;
using std::max;
struct Tick {int state,n;};
struct Curve{
    int a,b,lo=1<<29,hi=0,nlo=1<<29,nhi=0;
    array<int,16> weak{},strong{};
    Curve(int x,int y):a(x),b(y){ weak.fill(1<<29); }
    int weight(int w,int ones)const{return (w-ones)*a+ones*b;}
    void add(int w,int ones,bool last){
        lo=min(lo,weight(w,ones));
        hi=max(hi,weight(w,ones));
        if(!last){ nlo=min(nlo,weight(w,ones));nhi=max(nhi,weight(w,ones)); }
    }
    void prefix(int j,int w,int ones){
        weak[j]=min(weak[j],weight(w,ones));
        strong[j]=max(strong[j],weight(w,ones));
    }
};
struct Algebra {
    Trie::Result g;
    vector<int> names,id;
    Lanes real[256];
    vector<Curve> limits={{1,1},{4,3},{2,1},{4,1},{8,1},{1,2},{1,4},{32,1},{1,32}};
    int root,stop;
    explicit Algebra(const Tree& t):g(Trie(t).reduce([&](int s){return s==t.end();})),id(g.size(),-1){
        for(int j=0;j<g.size();j++){
            int i=g.arcs[j][0];
            if(i<0) i=g.size()-1;
            if(id[i]<0){id[i]=int(names.size());names.push_back(i);}
        }
        root=id.back();stop=names.size();
        assert(root>=0&&stop<=15);
        for(int n=1;n<=8;n++)for(int x=0;x<1<<n;x+=2)real[key(x,n)]=transform(x,n);
        for(auto& a:limits) {
            a.prefix(root,0,0);
            for(int s=0;s<=t.end();s++){
                int j=g.size()-1,ones=0,w=t.lengths[s];
                a.add(w,__builtin_popcount(t.codes[s]),s==t.end());
                for(int h=1;h<w;h++) {
                    int x=(t.codes[s]>>(w-h))&1;ones+=x;
                    j=g.arcs[j][x];assert(j>=0);
                    if(!x){assert(id[j]>=0);a.prefix(id[j],h,ones);}
                }
            }
            for(int j=0;j<stop;j++)assert(a.weak[j]<=a.strong[j]);
        }
    }
    template<class Visit> Tick steps(int s,unsigned v,int w,Visit fn)const{
        if(s==stop)return {stop,0};
        int j=names[s],n=0;
        for(int i=0;i<w;i++){
            int x=w>8?i+1<w:((v>>(w-1-i))&1u);
            j=g.arcs[j][x];
            if(j<0){
                ++n;
                fn(i+1,j==-2);
                if(j==-2)return {stop,n};
                j=g.size()-1;
            }
        }
        assert(id[j]>=0);
        return {id[j],n};
    }
    Lanes transform(unsigned v,int w)const{
        Lanes a;
        for(int i=0;i<=stop;i++){
            auto e=steps(i,v,w,[](int,bool){});
            a.value[i]=(e.n<<4)|e.state;
        }
        return a;
    }
    // Continue with b after a. Carry the count in Z/16.
    static Lanes product(const Lanes& a,const Lanes& b){
        Lanes c;
        V x=a.v(),y=b.v(),mask=_mm_set1_epi8(15);
        c.store(_mm_add_epi8(_mm_andnot_si128(mask,x),_mm_shuffle_epi8(y,_mm_and_si128(x,mask))));
        return c;
    }
    int recover(int w,int ones,int residue,int policy,int first,int end)const{
        int l=0,h=w;
        int r=policy==0?1:policy==1?3:limits.size();
        for(int i=0;i<r;i++) {
            auto& a=limits[i];int e=a.weight(w,ones);
            if(a.hi)l=max(l,e/a.hi);
            if(a.lo)h=min(h,(e+a.lo-1)/a.lo);
            if(policy>=3){
                int low=max(0,e+a.weak[first]-a.strong[end]);
                int high=e+a.strong[first]-a.weak[end];
                assert(high>=low);
                l=max(l,(low+a.nhi-1)/a.nhi);
                h=min(h,high/a.nlo);
            }
        }
        int n=l+((residue-l)&15);
        assert(n<=h);
        return n+16>h?n:-1;
    }
};
struct Stats {
    U groups=0,keys=0,reads=0,joins=0,wide=0,batches=0,bits=0,ones=0,scalar=0,slack=0,
      visits=0,descents=0,ambiguous=0,gated=0,terminal=0,cert=0,certbits=0,all=0,
      whole=0,split=0,partials=0;
};
struct Item{
    int at,w,ones;
    unsigned x;
    Lanes action;
};
struct Packet{int at,end,id,count;};
template<int B> struct Group{
    Item a[4*B];int n=0;
    struct Fragment{int at,w;unsigned x;};
    Fragment list[2*B];
    const Algebra& t;
    Stats& s;
    Group(const Algebra& z,Stats& v):t(z),s(v){}
    void put(int at,int w,unsigned x){
        assert(n<2*B&&w>0);list[n++]={at,w,x};
    }
    int grid(const Block& f,int at,int before){
        ++s.batches;
        for(int j=0;j<B;j++,at+=8){
            unsigned inv=unsigned(f.prefix(at,8))^255u;
            if(!inv)continue;
            int end=at+8-__builtin_ctz(inv);
            if(end-before<=8)put(before,end-before,f.prefix(before,end-before));
            else{
                int h=at+__builtin_clz(inv)-23,w=h-before;
                put(before,w,w>8?0:(1u<<w)-2);
                if(end>h)put(h,end-h,f.prefix(h,end-h));
            }
            before=end;
        }
        return before;
    }
    __attribute__((noinline)) void fold(int k,int l,int r){
        assert(0<k&&k<4*B&&l<r&&r<=n);
        auto& v=a[k];
        if(r==l+1){
            auto z=list[l];
            v.at=z.at;v.w=z.w;v.x=z.x;
            v.ones=z.w>8?z.w-1:__builtin_popcount(z.x);
            if(v.w>8){v.action=t.transform(0,v.w);s.wide++;}
            else{v.action=t.real[key(v.x,v.w)];s.reads++;}
        }else{
            int mid=(l+r)/2;
            fold(k*2,l,mid);fold(k*2+1,mid,r);
            auto& p=a[k*2];auto& q=a[k*2+1];
            assert(p.at+p.w==q.at);
            v.at=p.at;v.w=p.w+q.w;v.ones=p.ones+q.ones;
            v.action=Algebra::product(p.action,q.action);++s.joins;
        }
    }
    struct Cursor{
        int q,left,end=-1;
        bool last=false;
    };
    __attribute__((noinline)) void locate(int k,int l,int r,int policy,Cursor& c){
        assert(0<k&&k<4*B&&l<r&&r<=n&&c.end<0&&c.left>0);
        auto& v=a[k];
        int x=v.action.get(c.q);
        int out=x&15;
        ++s.visits;
        int exact=-1;
        if(out==t.stop)++s.terminal;
        else {
            exact=t.recover(v.w,v.ones,x>>4,policy,c.q,out);
            if(exact<0)++s.ambiguous;
            else if(exact<c.left){
                c.left-=exact;c.q=out;++s.cert;
                s.certbits+=v.w;
                if(k==1)++s.whole;
                return;
            }else ++s.gated;
        }
        if(l+1==r){
            auto y=t.steps(c.q,v.x,v.w,[&](int j,bool last){
                if(c.end>=0)return;
                if(!--c.left||last){c.end=v.at+j;c.last=last;}
            });
            assert(y.state==out&&(y.n&15)==(x>>4));
            assert(exact<0||exact==y.n);
            c.q=y.state;
            s.scalar+=v.w;
            ++s.partials;
            return;
        }
        ++s.descents;int j=(l+r)/2;
        locate(k*2,l,j,policy,c);
        if(c.end<0)locate(k*2+1,j,r,policy,c);
    }
};
struct Program {
    Stats s;
    vector<Packet> part;
    template<int B> void scan(const Block& b,int start,int policy) {
        int ns=b.which.size(),at=start;
        std::map<int,Algebra> charts;
        for(int i=0,j;i<ns;i=j) {
            int id=b.which[i];j=i+1;
            while(j<ns&&b.which[j]==id)++j;
            auto& t=charts.try_emplace(id,b.trees[id]).first->second;
            typename Group<B>::Cursor c{t.root,50*(j-i)};
            int before=at,pos=at;
            while(c.end<0){
                Group<B> u(t,s);
                assert(pos+8*B+32<=int(b.b.size()*8));
                before=u.grid(b,pos,before);pos+=8*B;
                if(!u.n)continue;
                u.fold(1,0,u.n);
                s.bits+=u.a[1].w;
                s.ones+=u.a[1].ones;
                ++s.all;
                u.locate(1,0,u.n,policy,c);
                if(c.end>=0)++s.split;
            }
            s.slack+=pos-c.end;
            part.push_back({at,c.end,id,50*(j-i)-c.left});
            ++s.groups;at=c.end;
            if(c.last)break;
        }
        s.keys=charts.size()*255;
    }
    void verify(const Block& b){
        int j=0;
        for(auto p:part){
            Reader r{b.b,size_t(p.at)};
            assert(b.pos[j]==p.at);
            for(int i=0;i<p.count;i++){
                assert(b.which[j/50]==p.id);
                int a=b.trees[p.id].h.read(r);
                assert(a==b.code[j++]&&int(r.bit)==b.pos[j]);
            }
            assert(int(r.bit)==p.end);
        }
        assert(j==int(b.code.size()));
    }
};
}
