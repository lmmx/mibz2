#pragma once
#include "switches.hpp"
#include <unordered_map>
namespace late{
using namespace switches;
struct Frozen{
    u n=0;
    Bytes pool;
    V<u> ops;
    struct Cursor{u stop,at;bool operator==(const Cursor&)const=default;};
    V<Cursor> marks;
    void reset(){
        n=0;pool.clear();ops.clear();marks.clear();
    }
    void read(std::ifstream&f,Bytes&d){
        u fields[5];f.read((char*)fields,sizeof(fields));assert(f);
        n=fields[0];pool.resize(fields[1]);ops.resize(fields[2]);marks.resize(fields[3]);d.resize(fields[4]);
        static_assert(sizeof(Cursor)==8&&sizeof(u)==4);
        static_assert(std::endian::native==std::endian::little);
        auto load=[&](auto&v){if(v.size())f.read((char*)v.data(),v.size()*sizeof(v[0]));assert(f);};
        load(pool);load(ops);load(marks);load(d);
    }
    bool operator==(const Frozen&)const=default;
};
struct Collector{
    std::unordered_map<std::string_view,u> seen;
    u unsplit=0,lits=0,distinct=0,litbytes=0;
    u names=0,uses=0;
    void start(Frozen&t){
        seen.clear();t.reset();unsplit=lits=distinct=litbytes=names=uses=0;
    }
    static V<u> counts(const Bytes&raw,u a,u e){
        V<u> v;
        for(u i=a;i+3<e;++i){
            if(raw[i+1]==raw[i]&&raw[i+2]==raw[i]&&raw[i+3]==raw[i]){
                i+=4;assert(i<e);v.push_back(i);
            }
        }
        return v;
    }
    void one(Frozen&t,const Bytes&raw,const Bytes&thick,u a,u e){
        auto alarm=counts(raw,a,e);u m=0;
        t.n+=e-a;
        auto add=[&](u i,u j,bool lit){
            if(i==j)return;
            u p=t.pool.size();
            if(lit){lits++;litbytes+=j-i;}
            else{
                uses++;
                auto key=std::string_view((const char*)raw.data()+i,j-i);
                auto [it,inserted]=seen.emplace(key,p);
                if(inserted){distinct+=j-i;names++;}else p=it->second;
            }
            if(p==t.pool.size())t.pool.insert(t.pool.end(),raw.begin()+i,raw.begin()+j);
            for(u x=i;x<j;x+=32){
                unsplit++;
                u hi=std::min(j,x+32),lo=x;
                auto put=[&](u right){
                    if(lo<right)t.ops.push_back(((p+lo-i)<<6)|(right-lo));
                };
                while(m<alarm.size()&&alarm[m]<hi){
                    assert(alarm[m]>=lo);
                    put(alarm[m]);
                    t.marks.push_back({u(t.ops.size()),p+(alarm[m]-i)});
                    lo=alarm[m++]+1;
                }
                put(hi);
            }
        };
        u from=a;
        for(u i=a;i<e;){
            if(!thick[i]){i++;continue;}
            u j=i++;
            while(i<e&&thick[i])i++;
            if(i-j>=8){
                add(from,j,true);add(j,i,false);from=i;
            }
        }
        add(from,e,true);assert(m==alarm.size());
    }
    void done(Frozen&t){
        assert(t.pool.size()==litbytes+distinct);
        t.pool.resize(t.pool.size()+32);
    }
};
inline Bytes colour(const Bytes&l){
    Bytes thick(l.size());
    for(u i=0;i<l.size();){
        u j=i+1;
        while(j<l.size()&&l[j]==l[i])j++;
        if(j-i>8)std::fill(thick.begin()+i,thick.begin()+j,1);
        i=j;
    }
    return thick;
}
inline void compare(const Block&z,const Lap&l,const Frozen&t,Collector&c){
    Bytes w=colour(z.l),thick(z.n);
    for(u x=0;x<z.n;x++)thick[l.when[x]]=w[l.psi[x]];
    Frozen ref;c.start(ref);c.one(ref,l.raw,thick,0,z.n);c.done(ref);
    assert(ref==t);
}
}
