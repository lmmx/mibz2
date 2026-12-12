#pragma once
#include "switches.hpp"
namespace borrow{
using namespace weighted;
using namespace switches;
// Input extraction separate from the diagnostics: form runs without
// a last-column or suffix array from actual moves and digit widths.
inline void emit_runs(const Front&alpha,const Tape&t,u p,Input&s){
    s.r.clear();s.n=0;s.p=p;Front live=alpha;u factor=1;
    for(u j=0;j+1<t.size();j++){
        u v=t[j],n=1;
        if(v>=2){live.pop(v-1);factor=1;}
        else{n=(v+1)*factor;factor*=2;}
        s.n+=n;
        if(!s.r.empty()&&b(s.r.back())==live.s[0])s.r.back()+=n<<8;
        else s.r.push_back((n<<8)+live.s[0]);
    }
    assert(s.n&&s.n<=900000&&p<s.n);
}
struct Encode{
    struct Stripe{
        u from,width,to,cut;
        b a,times;
        u donor=inf,length=0,mass=0;
    };
    struct Call{u id,delta,top,paid;};
    struct Chunk{u at=inf,n=0,next=0,raw=0,crc=0;};
    struct Counts{
        u base=0,split=0,peel=0,fresh=0,lit=0,cloned=0,bytes=0,zero=0,
         frames=0,depth=0,finds=0,steps=0,paid=0,cycles=0,holes=0;
    };
    V<Stripe> p;
    V<Call> open;
    V<Chunk> slots;
    V<u> pages,leaves;
    V<std::pair<u,u>> order;
    Bytes output;
    u n=0,end=0;
    Counts c;
    static constexpr u shift=4,active=inf-1;
    void arrange(const Input&s,const Segments&g,const Weigh&w,const V<Pair>&pairs,bool allocate=true){
        c={};n=s.n;end=w.exact;
        if(allocate)output.resize(end);
        p.clear();open.clear();pages.clear();order.clear();
        order.emplace_back(s.p,0);
        for(u j=0;j<pairs.size();j++)for(u k=0;k<2;k++)order.emplace_back(pairs[j].x+k,2*j+k+1);
        std::sort(order.begin(),order.end());
        leaves.resize(order.size());slots.assign(order.size(),{});
        std::array<u,256> mark{},stop{};
        u it=0;
        for(u a=0;a<256;a++){
            mark[a]=it;
            while(it<w.nodes.size()&&w.nodes[it].y<g.c[a]+g.h[a])it++;
            stop[a]=it;
        }
        assert(it==w.nodes.size());
        u border=0;
        for(u j=0;j<s.r.size();j++){
            auto r=g.runs[j];u y=r.y+aWidth(s,j),a=r.a,here=r.y;
            auto sub=[&](u left,u past,b letter,b times){
                if(left==past)return;
                assert(left<past);
                c.base++;
                u x=r.x+(left-r.y);u hi=r.x+(past-r.y);
                while(border<order.size()&&order[border].first<hi){
                    auto [hit,k]=order[border++];assert(x<=hit);
                    if(x<hit)p.push_back({x,hit-x,r.y+(x-r.x),inf,letter,times});
                    leaves[k]=p.size();p.push_back({hit,1,r.y+(hit-r.x),k,letter,times});
                    x=hit+1;
                }
                if(x<hi)p.push_back({x,hi-x,r.y+(x-r.x),inf,letter,times});
            };
            u&i=mark[a];
            while(i<stop[a]&&w.nodes[i].y<y){
                auto&e=w.nodes[i++];
                if(!e.accept)continue;
                assert(e.count==a&&e.y>=here);
                if(e.count==1&&e.label==a)continue;
                sub(here,e.y,r.a,1);here=e.y+1;
                while(i<stop[a]&&here<y&&w.nodes[i].y==here&&w.nodes[i].accept&&
                      (!a||w.nodes[i].label==e.label)){here++;i++;}
                sub(e.y,here,e.label,e.count);
            }
            sub(here,y,r.a,1);
        }
        assert(stop==mark&&border==order.size());
        c.split=c.base-s.r.size();c.peel=p.size()-c.base;
        u j=0;
        for(u x=0;x<n;x+=1<<shift){
            while(x>=p[j].from+p[j].width)j++;
            pages.push_back(j);
        }
    }
    static u aWidth(const Input&s,u j){return s.r[j]>>8;}
    u find(u x){
        assert(x<n);c.finds++;
        u k=pages[x>>shift];while(x>=p[k].from+p[k].width){k++;c.steps++;}
        return k;
    }
    bool put(const Stripe&t){
        if(end<t.times||c.paid>=n)return false;
        c.fresh++;c.lit+=t.times;end-=t.times;c.paid++;
        if(t.times)std::memset(output.data()+end,t.a,t.times);
        return true;
    }
    bool path(u tail){
        auto&q=p[leaves[tail]];
        u top=end,paid=c.paid;
        assert(q.cut==tail&&open.empty());
        if(!put(q))return false;
        u x=q.to;
        for(;;){
            u k=find(x);auto&t=p[k];u off=x-t.from;assert(off<t.width);
            if(!open.empty()&&(t.cut!=inf||t.width-off<p[open.back().id].width)){
                auto z=open.back();open.pop_back();auto&m=p[z.id];
                assert(m.donor==active&&z.top>=end&&z.paid<c.paid);
                m.donor=end;m.length=z.top-end;m.mass=c.paid-z.paid;m.to=x;
                x+=z.delta;continue;
            }
            if(t.cut!=inf){
                if(slots[t.cut].at!=inf)return false;
                slots[t.cut]={end,top-end,tail,c.paid-paid,0};return true;
            }
            if(t.donor==active)return false;
            if(t.donor!=inf){
                if(t.donor<end||end<t.length||n-c.paid<t.mass)return false;
                c.cloned++;c.bytes+=t.length;c.zero+=!t.length;
                end-=t.length;c.paid+=t.mass;
                if(t.length)std::memcpy(output.data()+end,output.data()+t.donor,t.length);
                x=t.to+off;
            }else{
                if(t.width>1){
                    t.donor=active;open.push_back({k,off,end,c.paid});c.frames++;
                    c.depth=std::max(c.depth,u(open.size()));
                }
                if(!put(t))return false;
                x=t.to;
            }
        }
    }
    bool render(bool rev){
        for(u j=0;j<order.size();j++){
            auto k=order[rev?order.size()-1-j:j].second;
            if(!path(k))return false;
        }
        if(end||c.paid!=n)return false;
        assert(c.bytes+c.lit==output.size());
        // Count cycles of the provisional completion after rendering,
        // solely as a diagnostic. It may be invalid in ordinary order.
        Bytes seen(slots.size(),0);
        for(u i=0;i<slots.size();i++)if(!seen[i]){
            c.cycles++;u x=i;
            while(!seen[x]){seen[x]=1;x=slots[x].next;}
            assert(x==i);
        }
        return true;
    }
    void seal(){
        for(auto&s:slots){
            u crc=0;
            for(u i=0;i<s.n;i++)crc=feed(crc,output[s.at+i]);
            s.crc=crc;
        }
    }
    bool stream(const Bytes&side,u expected,wide&fold,const Bytes*oracle)const{
        // Same modulo-2^64 sum and byte tail within each block as in
        // service.rs. Carry *bytes*, not a separate fragment tail sum.
        u k=0,fill=0,crc=~0u,count=0;wide word=0;
        if(1+side.size()*2!=slots.size())return false;
        for(u j=0;j<slots.size();j++){
            if(j&&!k)return false;
            const auto&t=slots[k];
            crc=advance.shift(crc,t.n)^t.crc;
            if(oracle){
                if(count+t.n>oracle->size()||
                    !std::equal(output.begin()+t.at,output.begin()+t.at+t.n,oracle->begin()+count))return false;
            }
            count+=t.n;
            u i=0;
            auto push=[&](b a){
                word|=wide(a)<<(8*fill++);
                if(fill==8){fold+=word;word=0;fill=0;}
            };
            while(i<t.n&&fill)push(output[t.at+i++]);
            while(t.n-i>=8){
                wide v;std::memcpy(&v,output.data()+t.at+i,8);
                static_assert(std::endian::native==std::endian::little);
                fold+=v;i+=8;
            }
            while(i<t.n)push(output[t.at+i++]);
            k=t.next;
            if(k&&side[(k-1)/2])k=((k-1)^1)+1;
        }
        while(fill--){fold+=b(word);word>>=8;}
        return !k&&count==output.size()&&~crc==expected;
    }
    wide bytes()const{
        return p.capacity()*sizeof(Stripe)+open.capacity()*sizeof(Call)+slots.capacity()*sizeof(Chunk)+
            (pages.capacity()+leaves.capacity())*4+order.capacity()*sizeof(std::pair<u,u>)+output.capacity();
    }
};
}
