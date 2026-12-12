#pragma once
#include "trie.hpp"
namespace markers {
// Lexicographic node key. Two bits per letter, trailing zeroes.
// Fixed fixture implementation handles up to 64 tag letters.
using Key=__uint128_t;
struct Page {
    Key key;
    int width=0;
    vector<Step> edge;
};
struct Fixed {
    const Route& r;const Physical& a;
    int B;
    vector<Page> v;
    vector<int> order;
    int groups=0,steps=0;
    explicit Fixed(const Route& u):r(u),a(r.a),B(2*a.b){assert(a.d+3+B<=64);}
    static Key digit(int x){return Key(x)<<126;}
    static Key push(Key s,int y){return (s>>2)|digit(y);}
    static Key rep(int n){return !n?0:(~Key(0)<<(128-2*n));}
    int page(Key word){
        int j=v.size();v.push_back({word,0,{}});return j;
    }
    void put(int u,int label,int width){
        if(!width)return;
        auto& z=v[u];z.width+=width;
        if(z.edge.empty()||z.edge.back().a!=label)z.edge.push_back({label,width});
        else z.edge.back().w+=width;
        ++steps;
    }
    int duration()const{return 2*(a.d+3+B)+1;}
    // Build low suffixes in physical source order by their masses.
    void stem(){
        int root=page(0);
        for(auto x:r.jobs)put(root,x.f?5:1,x.w);
        vector<int> ids(2*(B+1)),amount(B+1);
        for(int i=0;i<=B;i++)for(int f:{0,1})
            ids[2*i+f]=page(rep(i)|(digit(f+1)>>(2*i)));
        for(int t=0;t<int(a.order.size());t++)for(int f:{0,1}){
            int total=0;
            std::fill(amount.begin(),amount.end(),0);
            for(int j=r.starts[t];j<r.starts[t+1];j++){
                auto x=r.jobs[j];if(x.f!=f)continue;
                amount[B-x.r]+=x.w;total+=x.w;
            }
            auto y=a.order[t];bool rev=y.side&&y.k==a.q;
            for(int i=0;i<=B;i++){
                int u=ids[2*i+f],w=amount[i];total-=w;
                if(rev){put(u,1,w);put(u,3,total);}
                else{put(u,3,total);put(u,1,w);}
            }
            assert(!total);
        }
    }
    void extend(){
        int n=a.cells;
        vector<Summary> m(4*n*(B+1));
        auto at=[&](int i,int j,int e,int f)->Summary&{
            return m[(i+j)*(B+1)*2+2*e+f];
        };
        for(int i=0;i<int(a.order.size());i++){
            int u=a.order[i].channel;
            for(int j=r.starts[i];j<r.starts[i+1];j++){
                auto x=r.jobs[j];at(n,x.key,x.r,x.f).v[u].add(x.w,x.source);
            }
        }
        for(int h=n/2;h;h/=2)for(int j=0;j<h;j++)for(int e=0;e<=B;e++)for(int f:{0,1}){
            for(int s=0;s<6;s++)for(int y:{j,h+j}){
                auto p=at(h*2,y,e,f).v[s];at(h,j,e,f).v[s].add(p.w,p.id);
            }
        }
        for(int e=0;e<=B;e++)for(int f:{0,1}){
            int total=0;for(auto u:at(1,0,e,f).v)total+=u.w;
            if(!total)continue;
            // Prepend the first delimiter and the other unary
            // exponent. These nodes have no choices.
            Key tail=push(rep(B-e)|(digit(f+1)>>(2*(B-e))),1);
            for(int i=0;i<e;i++){put(page(tail),3,total);tail=push(tail,3);}
            put(page(tail),1,total);tail=push(tail,1);
            // High bits prepend in ordinary binary significance.
            auto visit=[&](auto self,Key word,int h,int j)->void{
                auto& state=at(h,j,e,f);
                int mass=0;for(auto w:state.v)mass+=w.w;
                if(!mass)return;
                int u=page(word);
                if(h==n){v[u].width=mass;return;}
                for(int s=0;s<6;s++){
                    auto l=at(2*h,j,e,f).v[s],b=at(2*h,h+j,e,f).v[s];
                    if(l.id<b.id){put(u,1,l.w);put(u,3,b.w);}
                    else{put(u,3,b.w);put(u,1,l.w);}
                }
                self(self,push(word,1),h*2,j);
                self(self,push(word,3),h*2,h+j);
            };
            visit(visit,tail,1,0);
        }
    }
    void rank(){
        order.resize(v.size());std::iota(order.begin(),order.end(),0);
        vector<int> aux(order.size());
        const int shift=std::max(2,32-__builtin_clz(a.m));
        const int offset=128-2*(a.d+B+3);
        vector<int> count(1<<shift);
        for(int i=offset;i<128;i+=shift){
            std::fill(count.begin(),count.end(),0);
            auto field=[&](int k){return int((v[k].key>>i)&mask(shift));};
            for(int j:order)++count[field(j)];
            int x=0;
            for(auto& y:count){int w=y;y=x;x+=w;}
            for(int j:order)aux[count[field(j)]++]=j;
            order.swap(aux);
        }
        for(int i=1;i<int(order.size());i++)assert(v[order[i-1]].key<v[order[i]].key);
    }
    Column make(){
        stem();extend();rank();
        Writer z(a.at[0][a.q]);
        for(int i:order)z.put(v[i].edge.empty()?0:4,v[i].width);
        for(int i:order)for(auto w:v[i].edge)z.put(w.a,w.w);
        assert(z.c.n==duration()*a.n);
        z.delay(7,8,r.first);z.delay(10,2,r.second);
        auto y=counts(z.c);
        for(auto& u:z.c.runs){u.dest=y[u.symbol];y[u.symbol]+=u.len;}
        return std::move(z.c);
    }
};
// W emits 5 and X emits 8. Join their first cells in F order
// then replace both letters by a marker with a zero count.
inline Column diagonal(const Column& c,int m){
    auto f=counts(c);assert(f[6]-f[5]==m&&f[9]-f[8]==m);
    int n=2*m;
    Writer z(c.primary+n);
    // Desired F order: C, old 0..4, X0 then Y0, old 6,7,9,10,
    // four consecutive layers of the repeated value 11.
    z.put(11,n);
    const int letter[]={1,2,3,4,5,0,7,8,0,9,10};
    auto piece=[&](int l,int r){
        for(auto x:c.runs){
            int a=std::max(l,x.source),b=std::min(r,x.source+x.len);
            if(a<b)z.put(letter[x.symbol],b-a);
        }
    };
    piece(0,f[6]);piece(f[8],f[9]);piece(f[6],f[8]);piece(f[9],c.n);
    z.put(11,3*n);z.put(6,n);
    assert(z.c.n==c.n+5*n);
    auto b=counts(z.c);
    for(auto& a:z.c.runs){a.dest=b[a.symbol];b[a.symbol]+=a.len;}
    return std::move(z.c);
}
inline vector<int> from_offsets(int m,int b,const vector<int>& offsets){
    Physical a(m,b);assert(int(offsets.size())==2*m);
    vector<int> p(m,-1);
    for(int i=0;i<m;i++){
        int dt=offsets[2*i+1]-offsets[2*i]-5;
        assert(!(dt&1)&&dt>=0&&dt/2<m);
        int t=a.clock[dt/2];assert(p[t]<0);p[t]=m-1-i;
    }
    return p;
}
}
