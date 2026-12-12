#pragma once
#include "payload.hpp"
namespace toll{
using namespace payload;
using Cost=int64_t;
constexpr Cost D=1<<18;
constexpr u B=32;
// s=i D - sum_{1..i}d, prev=V[i]. delay contains V minus s,
// turned on exactly at the minimum useful width.
template<u W>Cost maximum(const V<u>&w,const V<Cost>&d){
    if(w.size()<W)return 0;
    Cost v=0,s=0,best=0;
    std::array<Cost,W> delay{};
    for(u j=1;j<w.size();j++){
        if(j>=W){best=std::max(best,delay[j%W]);v=std::max(v,D+s+best);}
        s+=D-d[w[j]];delay[j%W]=v-s;
    }
    return std::max(v,D+s+std::max(best,delay[w.size()%W]));
}
// Brute force arbitrary paid slots, including ties and overlaps.
// A disjoint family pays exactly its set of interior links. Conversely
// the components of any set of links are a disjoint family. Links spent
// on a short component never help this objective.
template<u W>void brute(u n,u seed){
    V<u> w(n,0),width(5);
    auto next=[&](){return seed=seed*1664525+1013904223;};
    for(u i=1;i<n;i++)++width[w[i]=1+(next()>>13)%4];
    V<Cost> d(5);
    for(u i=1;i<=4;i++)d[i]=(next()%(4*D))/(width[i]?width[i]:1);
    auto value=[&](u bits,bool group){
        u begin=0;Cost price=0,mass=0;
        for(u i=1;i<=n;i++){
            if(i<n&&(bits>>(group?w[i]-1:i-1)&1))price+=d[w[i]];
            else {if(i-begin>=W)mass+=D*(i-begin);begin=i;}
        }
        return mass-price;
    };
    Cost upper=0;
    for(u m=0;m<(1u<<(n-1));m++)upper=std::max(upper,value(m,false));
    assert(maximum<W>(w,d)==upper);
    for(u m=0;m<16;m++)assert(value(m,true)<=upper);
}
struct Layout{
    struct Edge {u x,width,key;};
    V<Edge> edge;
    V<u> units;
    u total=0;
    template<class Add>static void codes(const Block&z,Add one){
        u x=0,factor=1;
        for(u j=0;j+1<z.symbol.size();j++){
            auto s=z.symbol[j];
            u w=s<2?(1+s)*factor:1;
            one(x,w,j);x+=w;factor=s<2?factor*2:1;
        }
        assert(x==z.n);
    }
    void make(const Block&z,u type){
        edge.clear();units.clear();total=0;
        auto add=[&](u x,u w,u id){
            assert(w);
            if(!edge.empty()&&edge.back().key==id)edge.back().width+=w;
            else edge.push_back({x,w,id});
        };
        if(type==0){
            for(auto&r:z.runs)add(r.x,r.w,r.x);
            total=z.runs.size();
        }else{
            // Include EOB in the physical count, give it no links.
            u n=z.symbol.size();
            total=type==1?n:type==2?(n+49)/50:0;
            codes(z,[&](u x,u w,u j){
                u k=type==1?j:type==2?j/50:(z.bits[j+1]-1)/512;
                add(x,w,k);
            });
        }
    }
};
// Sort known incidence groups by descending width. New connections
// are inserted at a current boundary, so only two endpoint lengths
// are needed, never a tree, union-find or permutation update.
struct Profile{
    V<u> w,top,link,len;
    V<wide> units,gain;
    V<Cost> price,excess;
    V<wide> fees;
    wide all=0,actions=0,n=0;
    explicit Profile(){
        units.resize(900001);gain.resize(900001);
        for(wide i=D/2;i<=D*wide(1<<21);i*=2){
            fees.push_back(i);fees.push_back(i+i/2);
        }
        excess.assign(fees.size(),0);
    }
    void addunit(u width){++units.at(width);}
    void local(const Block&z,const Lap&l,Layout&g,const V<u>*pool){
        n+=z.n;all+=g.total;w.resize(z.n);u mx=0;
        for(auto r:g.edge){
            u c=r.width-u(z.p-r.x<r.width);
            if(!pool)addunit(c);
            else c=pool->at(r.key);
            mx=std::max(mx,c);
            for(u j=0;j<r.width;j++)w[l.when[r.x+j]]=c;
        }
        w[0]=0;
        top.assign(mx+1,0);len.assign(z.n,1);link.resize(z.n);
        for(u i=1;i<z.n;i++){
            assert(w[i]);link[i]=top[w[i]];top[w[i]]=i;
        }
        wide got=0;
        for(u b=mx;b;b--)for(u i=top[b];i;i=link[i]){
            u a=len[i-1],j=len[i],c=a+j;
            assert(i>=a&&i+j<=z.n);
            auto weight=[](u x){return x>=B?x:0;};
            u pay=weight(c)-weight(a)-weight(j);
            gain[b]+=pay;got+=pay;
            len[i-a]=len[i+j-1]=c;
        }
        assert(got==(z.n>=B?z.n:0));
        if(z.n<B)return;
        price.resize(mx+1);
        for(u k=0;k<fees.size();k++){
            if(fees[k]>=wide(2*D)*mx)break;
            for(u r=1;r<=mx;r++)price[r]=fees[k]/r;
            auto t=maximum<B>(w,price);
            assert(t>=0&&t<=Cost(z.n)*D);excess[k]+=t;
        }
    }
    void print(u type,std::ostream&out){
        std::cerr<<"type "<<type<<" total "<<all<<" edges "<<n<<" groups by width "<<units.size()<<"\n";
        for(u j=0;j<units.size();j++)if(units[j]||gain[j])
            out<<type<<"\t0\t"<<j<<'\t'<<units[j]<<'\t'<<gain[j]<<'\n';
        for(u j=0;j<fees.size();j++)out<<type<<"\t1\t"<<fees[j]<<'\t'<<excess[j]<<'\t'<<D<<'\n';
        out<<type<<"\t2\t"<<all<<'\t'<<n<<'\t'<<B<<'\n';
    }
};
}
