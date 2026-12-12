#pragma once
#include "firstwrite.hpp"
namespace burst{
// A letter can anticipate four-letter equality, solely from its
// destination ordinal. Expose endpoints on the natural L scan.
struct Ordinal {
    struct Interval {u lo,hi;};
    struct Diag {u x,y,n;};
    std::array<u,256> base{};
    std::array<Interval,256> targets{};
    V<Diag> d;
    u starts=0;
    void prepare(const Input&s,bool need){
        std::array<u,256> freq{},next{};
        for(u v:s.r)freq[v&255]+=v>>8;
        std::exclusive_scan(freq.begin(),freq.end(),base.begin(),0u);
        targets.fill({0,0});d.clear();starts=0;
        if(!need)return;
        next=base;
        u i=0;
        for(u v:s.r){
            u a=v&255,w=v>>8;
            u x=std::max(i,base[a]),y=std::min(i+w,base[a]+freq[a]);
            if(x<y)d.push_back({x,next[a]+x-i,y-x});
            next[a]+=w;i+=w;
        }
        u j=0;
        for(u a=0;a<256;a++){
            u start=j;
            while(j<d.size()&&d[j].x<base[a]+freq[a])j++;
            if(j==start)continue;
            Diag f=d[start],z=d[j-1];
            u l=f.y,h=z.y+z.n;
            auto rank=[&](u p){
                auto e=std::lower_bound(d.begin()+start,d.begin()+j,p,
                    [](Diag b,u k){return b.x+b.n<=k;});
                return e==d.begin()+j?z.y+z.n:e->y+(p>e->x?p-e->x:0);
            };
            for(u k=2;k<4&&l<h;k++){l=rank(l);h=rank(h);}
            targets[a]={l,h};
            starts+=h-l;
        }
    }
    // Callback on each constant annotation piece. Bit 9 is the event.
    template<bool ALERT,class Add>
    void split(const Input&s,Add add) const{
        auto next=base;
        u x=0;
        for(u v:s.r){
            u a=v&255,w=v>>8,y=next[a];
            next[a]+=w;
            if constexpr(ALERT){
                auto q=targets[a];u l=std::max(q.lo,y),h=std::min(q.hi,y+w);
                if(l<h){
                    if(l>y)add(x,y,l-y,a);
                    add(x+l-y,l,h-l,a+512);
                    if(h<y+w)add(x+h-y,h,y+w-h,a);
                }else add(x,y,w,a);
            }else add(x,y,w,a);
            x+=w;
        }
        assert(x==s.n);
    }
};
struct BranchClock {
    struct Stack {u id,offset,end,first;};
    struct Tagged {u start,stop;};
    struct Count{
        u lookup=0,extra=0,leaves=0,defs=0,copies=0,short_bytes=0,long_bytes=0,long_copies=0,
          fresh=0,alarms=0,roots=0,portions=0,copied=0,annotated=0,marks=0,parts=0,peak=0;
    };
    V<Place> p;
    V<u> page,marks;
    V<Stack> stack;
    V<Tagged> spans;
    Ordinal ord;
    Count c;
    Bytes output;
    u n=0,end=0,first=0,enter=0;
    template<bool ALERT>
    void prepare(const Input&s){
        c={};stack.clear();marks.clear();spans.clear();
        n=end=s.n;p.clear();page.clear();output.resize(n);
        ord.prepare(s,ALERT);
        bool seen=false;
        ord.split<ALERT>(s,[&](u x,u y,u w,u a){
            ++c.parts;
            u t=s.p-x;
            if(t>=w){p.push_back({x,y,w,a,0,0});return;}
            assert(!seen);seen=true;
            if(t)p.push_back({x,y,t,a,0,0});
            p.push_back({s.p,0,1,256,0,0});
            if(t+1<w)p.push_back({s.p+1,y+t+1,w-t-1,a,0,0});
            enter=y+t;first=a;
        });
        assert(seen&&c.parts<=s.r.size()+512u);
        u j=0;
        for(u i=0;i<n;i+=16){
            while(i>=p[j].from+p[j].w)j++;
            page.push_back(j);
        }
    }
    u find(u x){
        c.lookup++;
        u j=page[x>>4];while(x>=p[j].from+p[j].w){c.extra++;j++;}
        return j;
    }
    template<int PLAN>
    void write(){
        constexpr bool carry=PLAN==1, fence=PLAN==2;
        auto put=[&](u a){
            assert(end);c.fresh++;output[--end]=b(a);
            if constexpr(PLAN)if(a&512){marks.push_back(end);c.alarms++;}
        };
        put(first);
        u inner=0,x=enter;
        for(;;){
            u id=find(x);
            auto&t=p[id];u dx=x-t.from;
            assert(dx<t.w);
            if(inner&&(inner>t.w-dx||t.a==256||(fence&&(t.a&512)))){
                auto z=stack.back();stack.pop_back();
                auto&old=p[z.id];
                old.to=x;old.start=end;old.len=z.end-end;
                assert(old.len&&old.len<=n&&inner==old.w);
                if constexpr(carry)if(z.first<marks.size()){
                    spans.push_back({z.first,u(marks.size())});
                    assert(spans.size()<(1u<<22));
                    old.a|=u(spans.size())<<10;
                    c.annotated++;
                }
                x+=z.offset;inner=stack.empty()?0:p[stack.back().id].w;
                continue;
            }
            if(!inner){
                if(t.a==256)break;
                c.roots++;
                if constexpr(fence)if(t.a&512){
                    put(t.a);x=t.to+dx;continue;
                }
            }
            if(t.len){
                u len=t.len;
                assert(len<=end&&t.start>=end&&t.start+len<=n);
                end-=len;
                std::memcpy(output.data()+end,output.data()+t.start,len);
                c.copies++;
                if(len>=16){c.long_bytes+=len;c.long_copies++;}else c.short_bytes+=len;
                if constexpr(carry)if(u i=t.a>>10){
                    auto q=spans[i-1];++c.portions;c.copied+=q.stop-q.start;
                    for(u j=q.start;j<q.stop;j++){
                        assert(marks[j]>=t.start&&marks[j]<t.start+len);
                        // Pass a value, never a reference into growing storage.
                        marks.push_back(end+(marks[j]-t.start));
                    }
                }
                x=t.to+dx;
            }else{
                if(t.w==1){c.leaves++;x=t.to;}
                else{
                    stack.push_back({id,dx,end,carry?u(marks.size()):0});
                    ++c.defs;c.peak=std::max(c.peak,u(stack.size()));
                    inner=t.w;x=t.to;
                }
                put(t.a);
            }
        }
        assert(stack.empty());c.marks=marks.size();
    }
    // A partial orbit gives one forward period stored at the buffer's
    // right end. Repeat the *same* phase of both letters and markers.
    void finish(){
        if(!end)return;
        auto period=n-end;
        assert(period);
        std::memmove(output.data(),output.data()+end,period);
        for(u i=period;i<n;){
            auto k=std::min(n-i,i);std::memcpy(output.data()+i,output.data(),k);i+=k;
        }
        if(marks.empty())return;
        auto value=std::move(marks);marks.clear();
        for(u k=(n-1)/period+1;k;k--)for(auto i:value){
            u x=i-end+(k-1)*period;
            if(x<n)marks.push_back(x);
        }
    }
    // Forward positions of accepted count bytes, and exact truncation.
    bool parse(V<u>&counts) const{
        counts.clear();u next=0;
        for(auto h=marks.rbegin();h!=marks.rend();h++){
            u i=*h;
            if(i<next||n-i<4)continue;
            if(n-i==4)return false;
            counts.push_back(i+4);next=i+5;
        }
        return true;
    }
};
}
