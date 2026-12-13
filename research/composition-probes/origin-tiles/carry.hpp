#pragma once
#include <map>
#include <limits>
#include <unordered_map>
namespace tiles {
constexpr u B=64;
using Line=std::array<unsigned char,B>;
struct Part {u d,s,n;};
void carry(u i,u group,const Lap& l,const Lap& q,const V<Passage>& spans){
    static std::ofstream f("carried.tsv");
    assert(f);
    auto src=text(l.decoded),goal=text(q.decoded);
    u n=src.size(),lines=(n+B-1)/B;
    V<Part> parts;
    V<u> left(lines),first(lines,inf),last(lines);
    std::unordered_map<Text,V<u>> starts;
    for(u a=0;a+B<=n;a+=B)starts[src.substr(a,B)].push_back(a);
    u cuts=0,attempts=0,hits=0,near=0,page=0,wide=0;
    for(auto v:spans){
        cuts+=bool(v.s%B);
        for(u j=0;j<v.n;){
            u s=v.s+j,line=s/B,m=std::min(v.n-j,B-s%B);
            left[line]++;
            first[line]=std::min(first[line],u(parts.size()));
            last[line]=u(parts.size());
            parts.push_back({v.d+j,s,m});
            j+=m;
        }
        for(u d=(v.d+B-1)/B*B;d+B<=v.d+v.n;d+=B){
            u a=v.s+(d-v.d);
            auto t=goal.substr(d,B);
            if(a%B==0 || src.substr(d,B)==t)continue;
            ++attempts;
            auto it=starts.find(t);
            if(it==starts.end())continue;
            ++hits;
            auto& at=it->second;
            auto p=std::lower_bound(at.begin(),at.end(),a);
            u best=p==at.end()?inf:*p-a;
            if(p!=at.begin())best=std::min(best,a-*std::prev(p));
            assert(best>0 && best<inf);
            near+=best<=256;
            page+=best<=4096;
            wide+=best<=65536;
        }
    }
    assert(parts.size()==lines+cuts);
    V<int> events(parts.size()+1);
    for(u j=0;j<lines;j++){
        assert(first[j]!=inf);
        events[first[j]]++;
        events[last[j]]--;
    }
    int active=0,peak=0;
    for(auto x:events){active+=x;peak=std::max(peak,active);}
    assert(!active);
    V<unsigned char> seen(lines);
    Bytes out(n);
    std::map<u,Line> cache;
    u hi=0,loaded=0,pos=0;
    for(auto p:parts){
        assert(pos==p.d);
        u k=p.s/B;
        auto [a,put]=cache.try_emplace(k);
        if(put){
            assert(!seen[k]);seen[k]=1;loaded++;
            std::memcpy(a->second.data(),l.decoded.data()+k*B,std::min(B,n-k*B));
        }
        assert(p.s%B+p.n<=B && left[k]);
        std::memcpy(out.data()+pos,a->second.data()+p.s%B,p.n);
        pos+=p.n;
        if(!--left[k])cache.erase(a);
        hi=std::max(hi,u(cache.size()));
    }
    assert(hi==u(peak) && loaded==lines && cache.empty() && pos==n && out==q.decoded);
    f<<i<<'\t'<<group<<'\t'<<n<<'\t'<<lines<<'\t'<<parts.size()<<'\t'<<cuts<<'\t'<<hi
     <<'\t'<<attempts<<'\t'<<hits<<'\t'<<near<<'\t'<<page<<'\t'<<wide<<'\n';
    f.flush();assert(f);
}
} // namespace tiles
