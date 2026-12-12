#pragma once
#include "pathpick.hpp"
namespace residence{
inline u scramble(u x){
    x^=x>>16;x*=0x7feb352du;x^=x>>15;x*=0x846ca68bu;return x^(x>>16);
}
struct Phase{
    V<u> rank,twice;
    Bytes raw;
    void read(const Block&z,const Lap&l){
        rank.resize(z.n);raw=l.raw;
        for(u j=0;j<z.n;j++)rank[l.when[j]]=j;
        assert(z.p==rank[0]);
    }
    void save(std::ostream&f)const{
        u n=raw.size();f.write((const char*)&n,4);
        f.write((const char*)rank.data(),4*n);
        f.write((const char*)raw.data(),n);assert(f);
    }
    void load(std::istream&f){
        u n;f.read((char*)&n,4);assert(f&&n<=900000);
        raw.resize(n);rank.resize(n);
        f.read((char*)rank.data(),4*n);
        f.read((char*)raw.data(),n);assert(f&&rank[0]<n);
    }
    Bytes mark;
    V<u> starts;
    struct Trial{
        u w=0,n=0,anchors=0,k=0,segments=0,active=0,slots=0;
        std::array<u,2> m1{},m2{},work{};
    };
    Paths price;
    Trial run(u w){
        Trial r;r.w=w;u n=r.n=raw.size();assert(mark.size()==n);
        starts.clear();mark[0]=1;u last=n;
        for(u j=n;j--;){
            r.anchors+=mark[j];
            if(mark[j]||last-j==w){starts.push_back(j);last=j;}
        }
        assert(last==0);r.k=starts.size();
        std::reverse(starts.begin(),starts.end());
        V<u> id(n,inf);
        for(u j:starts){assert(id[rank[j]]==inf);id[rank[j]]=0;}
        u k=0,prior=inf;
        for(u j=0;j<n;j++)if(id[j]!=inf){
            r.active+=prior==inf||(j>>4)!=(prior>>4);
            r.segments+=prior==inf||j!=prior+1;
            prior=j;id[j]=k++;
        }
        assert(k==r.k);r.slots=(r.k+15)>>4;
        for(u a=0;a<2;a++){
            auto&v=price.kept;v.lines=a?r.slots:(n+15)/16;
            v.n=v.offers=0;v.rows.clear();
            u previous=0;
            for(u j:starts){
                assert(j-previous<=w&&rank[j]<n&&id[rank[j]]<r.k);
                v.see((a?id[rank[j]]:rank[j])>>4,true);previous=j;
            }
            assert(n-previous<=w&&v.n==r.k&&r.k>=n/w);
            r.m1[a]=price.optimal(v,512);r.m2[a]=price.optimal(v,4096);
            r.work[a]=4*r.k+8*r.m1[a]+24*r.m2[a];
        }
        return r;
    }
    V<u> queue;
    void minimum(u radius){
        u n=raw.size(),length=2*radius+1;
        queue.resize(n+length);u head=0,tail=0;
        auto index=[&](u i){return i<n?i:i%n;};
        for(u j=0;j<n+length-1;j++){
            if(j>=length&&queue[head]<=j-length)head++;
            u v=rank[index(j)];
            while(head<tail&&rank[index(queue[tail-1])]>v)tail--;
            queue[tail++]=j;
            if(j+1>=length)mark[j+1-length]=queue[head]+radius==j;
        }
    }
    template<class T>void trials(T act){
        u n=raw.size();mark.resize(n);
        auto test=[&](const std::string&name,bool extra){
            act(name,run(3));
            if(extra){act(name,run(2));act(name,run(4));}
        };
        auto pick=[&](auto pred){
            for(u j=0;j<n;j++)mark[j]=pred(j);
        };
        pick([](u){return false;});test("fixed",true);
        auto p=[&](u j){return j?j-1:n-1;};
        auto q=[&](u j){return j+1<n?j+1:0;};
        for(b c:{34,44,47,58,80,123,125}){
            pick([&](u j){return raw[j]==c;});
            test("F"+std::to_string(c),c==123||c==44);
        }
        pick([&](u j){return raw[p(j)]!=raw[j];});test("LFdiff",false);
        pick([&](u j){return raw[j]<raw[q(j)];});test("rise",false);
        pick([&](u j){return raw[p(j)]==raw[j];});test("same",false);
        for(u radix:{8,16,32,64,128,256}){
            pick([&](u j){return rank[j]*radix<n;});test("low"+std::to_string(radix),radix==32);
        }
        for(u rad:{4,8,12,16,24,32,48,64,96}){
            minimum(rad);test("minimum"+std::to_string(rad),rad==12||rad==32);
        }
        V<u> hash(n);
        for(u j=0;j<n;j++){
            u x=j,tag=0;for(u r=0;r<4;r++){tag=tag*256+raw[x];x=q(x);}
            hash[j]=scramble(tag^0x9e3779b9u);
        }
        for(u d:{8,16,32,64,128}){
            pick([&](u j){return !(hash[j]&(d-1));});test("hash"+std::to_string(d),d==32);
        }
    }
};
}
