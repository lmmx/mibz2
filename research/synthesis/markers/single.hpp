#pragma once
#include "fixed.hpp"
namespace markers {
// Live mass before a packet, paid once per packet. The total
// work of the tree is O(q log q) with q=ceil(m/b).
struct Masses {
    vector<int> v;
    int work=0;
    explicit Masses(int q):v(q+1){}
    void add(int i,int w){for(++i;i<int(v.size());i+=i&-i){v[i]+=w;++work;}}
    int before(int i){
        int x=0;for(;i;i-=i&-i){x+=v[i];++work;}return x;
    }
};
struct Orders {
    vector<int> x,y,z;
    int work=0;
    explicit Orders(const Route& r){
        const auto& a=r.a;int b=a.b,q=a.q;
        vector<int> table(q),base(q),chron(q);
        Masses px(q),py(q);
        int j=0,t=0;
        for(auto c:a.order)if(!c.side){
            int h=q-c.k,l=std::min(b,a.m-h*b);
            table[h]=t;chron[t]=h;base[h]=j;
            px.add(t,l);py.add(h,l);j+=l;++t;
        }
        assert(j==a.m&&t==q);
        for(int h=0;h<q;h++){
            int l=std::min(b,a.m-h*b);
            int i=px.before(table[h]);px.add(table[h],-l);
            for(int u=0;u<l;u++)x.push_back(i+r.first[base[h]+u]);
        }
        for(int j=q-1;j>=0;j--){
            int h=chron[j],l=std::min(b,a.m-h*b);
            int i=py.before(h);py.add(h,-l);
            U live=mask(l);
            int t[32];
            for(int u=0;u<l;u++){
                int rank=r.second[base[h]+u];
                int time=select(live,rank);live^=U(1)<<time;
                t[u]=time-rank;
            }
            for(int u=l-1;u>=0;u--)y.push_back(i+t[u]);
        }
        for(int k=a.m;k;k--)z.push_back(k-1);
        work=px.work+py.work;
    }
};
// T is the cost of one ordinary tag. Each LF lane returns
// through one new marker at the old terminal, targeting A[q].
inline Column single(Fixed& x,const Orders& d){
    x.stem();x.extend();x.rank();
    auto& a=x.a;int m=a.m,at=a.at[0][a.q];
    Writer head(at);
    for(int i:x.order)head.put(x.v[i].edge.empty()?0:4,x.v[i].width);
    for(int i:x.order)for(auto w:x.v[i].edge)head.put(w.a,w.w);
    assert(head.c.n==x.duration()*a.n);
    head.delay(7,8,d.x);head.delay(10,11,d.y);head.delay(13,2,d.z);
    Writer out(at+m);out.put(17,m);
    int n=0;
    for(auto r:head.c.runs){
        if(r.symbol){out.put(r.symbol+3,r.len);continue;}
        int l=n,h=n+r.len;
        auto range=[&](int i,int j){return std::max(0,std::min(h,j)-std::max(l,i));};
        out.put(1,range(0,at));out.put(0,range(at,at+m));out.put(3,range(at+m,a.n));
        n=h;
    }
    out.put(17,3*m);out.put(2,m);
    assert(n==a.n&&out.c.n==x.duration()*a.n+m*(3*m+5));
    auto f=counts(out.c);assert(f[2]==out.c.primary);
    for(auto& u:out.c.runs){u.dest=f[u.symbol];f[u.symbol]+=u.len;}
    return std::move(out.c);
}
// No observed length is needed. It follows from m and b.
inline vector<int> one_per_lane(int m,int b,const vector<int>& offsets){
    Physical a(m,b);int T=2*(a.d+3+2*b)+1;
    int length=a.n*T+m*(3*m+4);
    assert(int(offsets.size())==m&&offsets[0]==5);
    vector<int> p(m,-1);
    for(int j=0;j<m;j++){
        int delta=(j+1<m?offsets[j+1]:offsets[0]+length)-offsets[j];
        assert(delta&1);
        int g=delta/2-m-2-T;
        int h=g/(T+b),u=g%(T+b),t=h*b+u;
        assert(g>=0&&u<b&&t<m&&p[t]<0);
        p[t]=m-1-j;
    }
    return p;
}
}
