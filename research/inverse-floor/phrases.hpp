#pragma once
#include "boundary.hpp"
namespace burst {
struct Phrases {
    struct Candidate {u start,id;};
    struct Stat {u emitted=0,words=0,pool=0,literal=0,ops=0,bytes=0,spans=0;};
    V<u> len,keep;
    V<Candidate> hits;
    void collect(const Meridian&b){
        len.resize(b.bands.size());keep.resize(len.size());hits.clear();
        for(u k=0;k<len.size();k++){
            auto t=b.bands[k];u n=0;
            for(u x=t.begin;x<t.end;x++)n+=b.q.p[b.direct[x]].len;
            len[k]=n;
        }
        u i=b.q.mark,pos=0;
        for(u j=0;j<b.q.m;j++){
            auto t=b.perm[i];i=t.next;
            u k=t.band;
            if(len[k]&&b.bands[k].width>1)hits.push_back({pos,k});
            pos+=len[k]+1;
        }
        assert(i==b.q.mark&&pos==b.q.n);
    }
    static bool choose(u length,u width,bool end,bool rate,u gate){
        if(!length||width==1)return false;
        u n=length+end;
        return rate?(width-1)*n>=width*gate:n>=gate;
    }
    Stat price(const Meridian&b,bool end,bool rate,u gate){
        Stat s;
        for(u k=0;k<len.size();k++){
            auto w=b.bands[k].width;
            u n=choose(len[k],w,end,rate,gate)?len[k]+end:0;
            keep[k]=n;
            if(n){s.pool+=n;s.words++;}
        }
        u i=0,cut=0;
        auto pay=[&](u n){
            if(!n)return;
            s.spans++;
            s.ops+=(n+31)/32;
            while(cut<b.edits.size()&&b.edits[cut]<i+n){
                u v=b.edits[cut++]-i;
                assert(v<n);
                if(v%32)s.ops++;
                if(v%32!=31&&v+1<n)s.ops++;
                --s.ops;
            }
            i+=n;
        };
        for(auto t:hits)if(u n=keep[t.id]){
            assert(t.start>=i);
            s.literal+=t.start-i;
            pay(t.start-i);pay(n);s.emitted++;
        }
        s.literal+=b.q.n-i;pay(b.q.n-i);
        assert(cut==b.edits.size());
        s.bytes=s.pool+s.literal+4*s.ops+32+8*b.edits.size();
        return s;
    }
};
}
