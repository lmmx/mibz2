#pragma once
#include <fstream>
#include <string_view>
#include <unordered_set>
namespace tiles {
struct Passage {u d,s,n;};
struct Result {u full,diff,one,unaligned,fixed,best,partial,seam;};
using Text=std::string_view;
Text text(const Bytes& a){
    return {reinterpret_cast<const char*>(a.data()),a.size()};
}
Result assess(const Bytes& old,const Bytes& now,const V<Passage>& spans,u b){
    Text a=text(old),z=text(now);
    assert(a.size()==z.size() && b>0);
    const u n=z.size();
    std::unordered_set<Text> dictionary;
    for(u i=0;i+b<=n;i+=b) dictionary.insert(a.substr(i,b));
    V<u> bins(b);
    Result out{};
    out.partial=n%b;
    u part=0;
    for(u j=0;j+b<=n;j+=b){
        ++out.full;
        auto t=z.substr(j,b);
        if(t==a.substr(j,b))continue;
        ++out.diff;
        if(dictionary.count(t)) ++out.one;
        while(part<spans.size() && spans[part].d+spans[part].n<=j)++part;
        assert(part<spans.size());
        auto v=spans[part];
        assert(v.d<=j && j<v.d+v.n);
        if(j+b>v.d+v.n){++out.seam;continue;}
        u p=v.s+(j-v.d);
        assert(p+b<=n);
        // Two old aligned tiles. The second might be a tail. Read only in bounds.
        u offset=p%b;
        u first=p-offset;
        auto left=a.substr(first,b);
        assert(left.size()==b);
        assert(t.substr(0,b-offset)==left.substr(offset));
        if(offset){
            auto right=a.substr(first+b,b);
            assert(right.size()>=offset);
            assert(t.substr(b-offset)==right.substr(0,offset));
        }
        ++out.unaligned;
        ++bins[offset];
    }
    out.fixed=bins[0];
    out.best=*std::max_element(bins.begin(),bins.end());
    assert(out.fixed<=out.one && out.one<=out.diff);
    assert(out.fixed<=out.best && out.best<=out.unaligned);
    assert(out.unaligned+out.seam==out.diff);
    return out;
}

} // namespace tiles
#include "carry.hpp"
namespace tiles {
void collect(u i,u group,const Lap& l,const Lap& q,const Starts& left,const Starts& right){
    static std::ofstream file("counts.tsv");
    assert(file && l.decoded.size()==q.decoded.size());
    V<Passage> spans;
    V<unsigned char> used(l.decoded.size());
    u total=0;
    for(auto x:right.rank){
        u d=q.before[x],s=l.before[x];
        u t=right.tags.tag[q.when[x]];
        assert(d==total && t==left.tags.tag[l.when[x]]);
        u n=t>>18;
        if(!n)continue;
        assert(d+n<=q.decoded.size() && s+n<=l.decoded.size());
        for(u k=0;k<n;++k){
            assert(!used[s+k] && q.decoded[d+k]==l.decoded[s+k]);
            used[s+k]=1;
        }
        total+=n;
        if(spans.empty() || spans.back().s+spans.back().n!=s)spans.push_back({d,s,n});
        else spans.back().n+=n;
    }
    assert(total==l.decoded.size());
    carry(i,group,l,q,spans);
    Bytes replay(total);
    u cursor=0,changed=0;
    for(auto r:spans){
        assert(r.d==cursor);
        std::memcpy(replay.data()+r.d,l.decoded.data()+r.s,r.n);
        cursor+=r.n;
    }
    assert(replay==q.decoded && cursor==total);
    for(u k=0;k<total;k++) changed+=l.decoded[k]!=q.decoded[k];
    for(u width:{8,16,32,64,4096}){
        auto v=assess(l.decoded,q.decoded,spans,width);
        file<<i<<'\t'<<group<<'\t'<<total<<'\t'<<changed<<'\t'<<spans.size()<<'\t'<<width
            <<'\t'<<v.full<<'\t'<<v.partial<<'\t'<<v.diff<<'\t'<<v.one<<'\t'<<v.fixed
            <<'\t'<<v.best<<'\t'<<v.unaligned<<'\t'<<v.seam<<'\n';
    }
    file.flush();assert(file);
}
} // namespace tiles
