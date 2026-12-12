#pragma once
#include "../calls/forward.hpp"
#include <immintrin.h>
namespace ranges {
using namespace calls;
using std::min;
using std::max;
struct View {
    int name=0,at=0;
    View cut(int i)const{return {name,i+at};}
    View flip()const{return {-name,at};}
};
struct Stack {
    struct Term {int limit;View x;};
    struct Node {int start,n,width;bool lanes;};
    vector<Node> a=vector<Node>(257);
    vector<Term> terms;
    int hnodes=0,vnodes=0,hmass=0,vmass=0;
    U matches=0,compared=0;
    void put(View x,int end){terms.push_back({end,x});}
    int top()const{return int(terms.size());}
    View record(int start,int w,bool lanes) {
        int n=top()-start;
        assert(n>0&&terms.back().limit==w);
        if(n==1){auto x=terms.back().x;terms.pop_back();return x;}
        if(lanes){++vnodes;vmass+=n;}else{++hnodes;hmass+=n;}
        a.push_back({start,n,w,lanes});
        return {int(a.size())-1,0};
    }
    void spell(View x,Bytes& out,bool reverse=false)const{
        int i=abs(x.name);
        reverse^=x.name<0;
        if(i<=256){assert(i);out.push_back(i-1);return;}
        auto v=a.at(i);assert(x.at>=0&&x.at<v.width);
        if(v.lanes){
            int l=v.start,r=l+v.n;
            while(l<r){
                int m=(l+r)/2;
                if(terms[m].limit<=x.at)l=m+1;else r=m;
            }
            int j=l==v.start?0:terms[l-1].limit;
            spell(terms[l].x.cut(x.at-j),out,reverse);
        }else {
            for(int k=0;k<v.n;k++)
                spell(terms[v.start+(reverse?v.n-1-k:k)].x.cut(x.at),out,reverse);
        }
    }
    bool equal(View i,View j) {
        if(i.name==j.name&&i.at==j.at)return true;
        if(abs(i.name)<=256&&abs(j.name)<=256)return abs(i.name)==abs(j.name);
        ++matches;
        Bytes x,y;spell(i,x);spell(j,y);
        compared+=x.size()+y.size();
        return x==y;
    }
};
// Intervals of missing positions are disjoint. Prefix parity, followed
// by rank, indexes the live set. The second use is a set of F starts.
struct Mask {
    vector<U> bits;
    vector<int> count;
    int n,used=0;
    explicit Mask(int m):bits(m/64+1),count(bits.size()),n(m){}
    void toggle(int p){assert(p>=0&&p<=n);bits[p/64]^=U(1)<<(p&63);}
    void hide(int at,int w){toggle(at);toggle(at+w);}
    __attribute__((target("pclmul,popcnt"))) void index(bool complement) {
        U carry=~U(0);
        for(int j=0;j<int(bits.size());j++){
            U& a=bits[j];
            if(complement){
                auto m=_mm_clmulepi64_si128(_mm_cvtsi64_si128(a),_mm_set1_epi64x(-1),0);
                a=carry^U(_mm_cvtsi128_si64(m));carry=0-(a>>63);
            }
            if(j+1==int(bits.size()))a&=(U(1)<<(n&63))-1;
            count[j]=used;used+=__builtin_popcountll(a);
        }
        assert(!complement||carry==~U(0));
    }
    bool has(int x)const{return (bits[x/64]>>(x&63))&1;}
    int rank(int x)const{
        return count[x/64]+__builtin_popcountll(bits[x/64]&((U(1)<<(x&63))-1));
    }
    int next(int x,int end,bool val)const{
        for(int j=x/64;x<end;x=(++j)*64){
            U b=(val?bits[j]:~bits[j])&(~U(0)<<(x&63));
            if(b)return min(end,j*64+__builtin_ctzll(b));
        }
        return end;
    }
};
struct System{
    Order d;
    vector<View> x;
    bool backward=true;
    int size()const{return int(x.size());}
    void load(const Column& c,bool both=false){
        d.load(c);
        for(auto a:d.e)x.push_back({a.word,0});
        if(both)*this=reversed().reversed();
    }
    void f_order(){
        Mask cuts(d.n);
        for(auto v:d.e)cuts.toggle(v.f);
        cuts.index(false);
        assert(cuts.used==size());
        d.F.resize(size());d.L.resize(size());
        int mark=-1;
        for(int i=0;i<size();i++){
            d.L[i]=i;
            d.F[cuts.rank(d.e[i].f)]=i;
            if(d.e[i].l==d.p)mark=i;
        }
        assert(mark>=0&&d.e[mark].w==1);
        int f=0,l=0;
        for(int i=0;i<size();i++){
            assert(d.e[i].l==l&&d.e[d.F[i]].f==f);
            l+=d.e[i].w;f+=d.e[d.F[i]].w;
        }
        assert(l==d.n&&f==d.n);
    }
    void push(int f,int l,int w,View v){
        assert(w>0);d.e.push_back({f,l,w,0});x.push_back(v);
    }
    System reversed()const{
        System q;q.backward=!backward;q.d.p=d.p;q.d.n=d.n;
        for(int i:d.F){
            auto a=d.e[i];
            auto put=[&](int u,int v){if(u<v)q.push(a.l+u,a.f+u,v-u,x[i].cut(u).flip());};
            int h=d.p-a.f;
            if(h<0||h>=a.w)put(0,a.w);
            else{put(0,h);put(h,h+1);put(h+1,a.w);}
        }
        q.f_order();
        return q;
    }
    // A final on-demand evaluator. No unpacked column or per-row table.
    Bytes read(const Stack& bank,int total)const {
        Bytes out;out.reserve(total);
        int p=d.p;
        for(int i=0;i<d.n;i++){
            auto a=std::upper_bound(d.e.begin(),d.e.end(),p,[](int n,Edge a){return n<a.l;})-1;
            int u=p-a->l;
            bank.spell(x[a-d.e.begin()].cut(u),out);
            p=a->f+u;assert((p==d.p)==(i+1==d.n));
        }
        assert(int(out.size())==total);
        if(backward)std::reverse(out.begin(),out.end());
        return out;
    }
};
struct Stats{
    U n=0,r=0,units=0,wide=0,heads=0,calls=0,equal=0,tests=0,mass=0,
      fragments=0,align=0,allowed=0,rejected=0,after=0,names=0,nextunits=0,
      nextwide=0,hnodes=0,vnodes=0,hterms=0,vterms=0,compare=0;
    int maxw=0;
};
struct Contraction{
    Stack& bank;
    const System& sys;
    int k,policy;
    Stats bill;
    Builder u;
    vector<View> compiled;
    Mask live;
    Contraction(Stack& a,const System& s,int t,int mode):
        bank(a),sys(s),k(t),policy(mode),u(s.d),compiled(sys.size()),live(s.d.n){}
    void build(){
        auto& d=sys.d;
        u.build(false,k);
        auto& b=bill;
        b.r=d.e.size();b.n=d.n;b.heads=u.b.heads;b.calls=u.b.calls;
        b.equal=u.b.links;b.tests=u.b.binary;
        b.hnodes=bank.hnodes;b.hterms=bank.hmass;
        for(int j:d.L){
            b.units+=d.e[j].w==1;
            b.wide+=d.e[j].w>k;
        }
        for(int j:u.heads){
            int top=bank.top();
            int w=u.width(j);
            for(int h=j;h>=0;h=u.g[h].next){
                if(h!=j){live.hide(u.lower(h),w);b.mass+=w;}
                bank.put(sys.x[h],w);
                for(int m=0;m<u.g[h].count;m++){
                    auto t=u.children[u.g[h].begin+m];
                    bank.put(compiled[t.id].cut(t.delta),w);
                    live.hide(u.lower(t.id)+t.delta,w);b.mass+=w;
                }
            }
            compiled[j]=bank.record(top,w,false);
        }
        live.index(true);
        assert(live.used+b.mass==b.n&&live.has(d.p));
        b.hnodes=bank.hnodes-b.hnodes;b.hterms=bank.hmass-b.hterms;
    }
    System project(bool both=false){
        auto& b=bill;auto& d=sys.d;
        b.vnodes=bank.vnodes;b.vterms=bank.vmass;b.compare=bank.compared;
        System result;result.d.n=live.used;result.d.p=live.rank(d.p);result.backward=sys.backward;
        int start=0,g=0,f=-1,top=bank.top();
        View prev;
        auto flush=[&](){
            if(!g)return;
            result.push(f,start,g,bank.record(top,g,true));
            top=bank.top();start+=g;g=0;
        };
        auto append=[&](int l,int to,int w,View v){
            assert(w>0&&live.has(l)&&live.has(to)&&start+g==live.rank(l));
            ++b.fragments;
            int z=live.rank(to);
            bool joint=g&&f+g==z&&start!=result.d.p&&start+g!=result.d.p;
            if(both)joint&=f!=result.d.p&&z!=result.d.p;
            if(joint)++b.align;
            bool can=joint&&(policy==2||(policy==1&&bank.equal(prev,v)));
            if(joint&&!can)++b.rejected;
            b.allowed+=can;
            if(!can){flush();f=z;}
            g+=w;
            bank.put(v,g);prev=v;
        };
        for(int j:d.L){
            auto a=d.e[j];
            if(a.w<=k)append(a.l,a.f,a.w,sys.x[j]);
            else if(compiled[j].name){
                int end=a.l+a.w;
                for(int x=a.l;x<end;){
                    x=live.next(x,end,true);if(x==end)break;
                    int y=live.next(x,end,false);
                    append(x,u.g[j].end+x-a.l,y-x,compiled[j].cut(x-a.l));
                    x=y;
                }
            }
        }
        flush();
        assert(start==result.d.n);
        result.f_order();
        b.vnodes=bank.vnodes-b.vnodes;b.vterms=bank.vmass-b.vterms;b.compare=bank.compared-b.compare;
        b.after=result.d.n;b.names=result.size();
        for(auto t:result.d.e){
            b.nextunits+=t.w==1;b.nextwide+=t.w>k;
            b.maxw=max(b.maxw,t.w);
        }
        return result;
    }
};
}
