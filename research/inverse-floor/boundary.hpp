#pragma once
#include "anchor.hpp"
#include "descent.hpp"
namespace burst {
struct Meridian {
    struct Thin {u a,pos,w;};
    struct Part {u begin,end,label,dst,width;};
    struct Edge {u next,band;};
    static constexpr u flag=1u<<31;
    Ink q;
    Descent z;
    Ordinal ord;
    V<Thin> thin;
    V<Part> bands;
    V<u> direct,terms,events,edits,uses;
    V<Edge> perm;
    u displaced=0,alarms=0,visits=0,unique=0,maximum=0,vol=0;
    template<bool ALERT>
    void setup(const Input&s,u h){
        q.n=s.n;q.m=0;q.mark=inf;q.c={};q.p.clear();q.page.clear();
        for(auto&v:q.entrances)v.clear();
        thin.clear();displaced=0;
        std::array<u,256> tot{},pos{};
        ord.prepare(s,ALERT);
        auto add=[&](u x,u y,u w,u a,bool keep){
            if(!w)return;
            if(!keep){q.p.push_back({x,y,w,a,0,0});return;}
            if(s.p-x<w)q.mark=q.m+s.p-x;
            u signal=a&512?flag:0;
            auto&v=q.entrances[a&255];
            if(!v.empty()&&(v.back().w&flag)==signal&&v.back().x+(v.back().w&~flag)==y)
                v.back().w+=w;
            else v.push_back({y,w|signal});
            if(!q.p.empty()&&q.p.back().a==256)q.p.back().w+=w;
            else q.p.push_back({x,q.m,w,256,0,0});
            thin.push_back({a&255,q.m,w});q.m+=w;tot[a&255]+=w;
        };
        u end=0,index=0;bool was=false;
        ord.split<ALERT>(s,[&](u x,u y,u w,u a){
            if(x==end){
                u width=s.r[index++]>>8;end=x+width;was=width<=h;
            }
            assert(x+w<=end);
            if(was||a&512){
                if(!was)displaced+=w-u(s.p-x<w);
                add(x,y,w,a,true);
            }else if(s.p-x<w){
                auto l=s.p-x;
                add(x,y,l,a,false);add(s.p,y+l,1,a,true);add(s.p+1,y+l+1,w-l-1,a,false);
            }else add(x,y,w,a,false);
        });
        assert(q.mark<q.m&&end==s.n&&index==s.r.size());
        std::exclusive_scan(tot.begin(),tot.end(),pos.begin(),0u);
        q.thin.resize(q.m);
        for(auto x:thin){
            std::iota(q.thin.begin()+pos[x.a],q.thin.begin()+pos[x.a]+x.w,x.pos);
            pos[x.a]+=x.w;
        }
        u k=0;
        for(u i=0;i<q.n;i+=16){
            while(i>=q.p[k].from+q.p[k].w)k++;
            q.page.push_back(k);
        }
    }
    bool downward(){
        z.order(q,1);
        return z.compile<true>(q);
    }
    bool immediate(){
        perm.resize(q.m);bands.clear();direct.clear();
        uses.assign(q.p.size(),0);
        visits=0;vol=0;unique=0;maximum=0;
        u v=0;
        for(u a=0;a<256;a++)for(auto gap:q.entrances[a]){
            auto stop=gap.x+(gap.w&~flag);
            u label=a|((gap.w&flag)?512:0);
            for(u x=gap.x;x<stop;){
                u y=x,w=stop-x,start=direct.size(),dst=0;
                for(;;){
                    auto id=q.find(y);auto&k=q.p[id];
                    u dx=y-k.from;assert(dx<k.w);
                    w=std::min(w,k.w-dx);
                    if(k.a==256){dst=k.to+dx;break;}
                    assert(k.len&&z.links[id].prior==inf);
                    direct.push_back(id);
                    if(direct.size()>q.n)return false;
                    y=k.to+dx;
                }
                maximum=std::max(maximum,u(direct.size())-start);
                for(u i=start;i<direct.size();i++){
                    auto id=direct[i];auto&k=q.p[id];
                    if(!uses[id])unique+=k.len;
                    uses[id]+=w;
                    assert(uses[id]<=k.w);
                    vol+=w*k.len;visits+=w;
                }
                if(vol>q.n||dst+w>q.m||v+w>q.m)return false;
                for(u j=0;j<w;j++)perm[dst+j]={q.thin[v+j],u(bands.size())};
                bands.push_back({start,u(direct.size()),label,dst,w});
                v+=w;x+=w;
            }
        }
        return v==q.m&&vol==q.n-q.m;
    }
    // Full-orbit test driver. No text or dense LF available here.
    bool orient(){
        terms.clear();events.clear();edits.clear();alarms=0;
        u x=q.mark,pos=0;
        for(u j=0;j<q.m;j++){
            if(j&&x==q.mark)return false;
            auto edge=perm[x];
            auto r=bands[edge.band];
            for(u i=r.end;i>r.begin;){
                auto id=direct[--i];auto&k=q.p[id];terms.push_back(id);pos+=k.len;
            }
            if(r.label&512){
                events.push_back(pos);alarms++;
                if((edits.empty()||pos>edits.back())&&pos+4<=q.n){
                    if(pos+4==q.n)return false;
                    edits.push_back(pos+4);
                }
            }
            terms.push_back(flag|(r.label&255));pos++;
            x=edge.next;
        }
        return x==q.mark&&pos==q.n&&alarms==ord.starts;
    }
    void check(const Input&s,bool marks){
        u i=0;
        for(auto id:terms){
            if(id&flag)assert(b(id)==s.truth.at(i++));
            else{
                auto&e=q.p[id];assert(e.start+e.len<=z.pool.size()&&i+e.len<=q.n);
                assert(!std::memcmp(z.pool.data()+e.start,s.truth.data()+i,e.len));i+=e.len;
            }
        }
        assert(i==q.n);
        if(!marks)return;
        V<u> want,actual;
        for(u i=0;i<s.n;i++){
            bool ok=true;
            for(u j=1;j<=3;j++)ok&=s.truth[(i+j)%s.n]==s.truth[i];
            if(ok)want.push_back(i);
        }
        for(u i=0;i+3<s.n;i++){
            auto&t=s.truth;
            if(t[i]==t[i+1]&&t[i]==t[i+2]&&t[i]==t[i+3]){i+=4;assert(i<s.n);actual.push_back(i);}
        }
        assert(want==events&&actual==edits);
    }
    struct Pay {
        u ops=0,literal=0,unique=0,red=0,full=0,lean=0,spans=0,pieces=0;
    };
    // Price all commands, even those partially replaced by a count.
    // Match cursor.rs, splitting within each original 32B chunk.
    Pay price(u gate)const{
        Pay p;u start=0,cut=0,gap=0;
        for(u i=0;i<q.p.size();i++)if(uses[i]&&q.p[i].len>=gate)p.unique+=q.p[i].len;
        auto push=[&](u n){
            if(!n)return;
            p.spans++;
            p.ops+=(n+31)/32;
            while(cut<edits.size()&&edits[cut]<start+n){
                assert(edits[cut]>=start);
                u v=edits[cut++]-start;
                if(v%32)p.ops++;
                if(v%32!=31&&v+1<n)p.ops++;
                --p.ops;
            }
            start+=n;
        };
        for(auto j:terms){
            if(j&flag){gap++;continue;}
            auto&k=q.p[j];
            if(k.len<gate){gap+=k.len;continue;}
            push(gap);p.literal+=gap;gap=0;
            push(k.len);p.pieces++;
        }
        push(gap);p.literal+=gap;
        assert(start==q.n&&cut==edits.size());
        p.red=32+p.literal+4*p.ops+8*edits.size();
        p.full=p.red+z.pool.size();p.lean=p.red+p.unique;
        return p;
    }
};
}
