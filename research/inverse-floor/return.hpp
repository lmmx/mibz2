#pragma once
#include "rootline.hpp"
namespace layers {
using namespace rooted;
struct Dir{
    wide endings=0;
    u count=0,unused=0;
};
struct RunLF{
    u end,add;
    u bound()const{return end&0xffffff;}
    u letter()const{return end>>24;}
};
struct Input{u length;u letter;};
inline V<Input> from(const Block&b){
    V<Input> v;v.reserve(b.runs.size());
    for(auto r:b.runs)v.push_back({r.w,b.l[r.x]});
    return v;
}
struct Index{
    V<Dir> dir;
    V<RunLF> tab;
    u n=0;
    void set(const V<Input>&runs){
        std::array<u,256> c{};
        n=0;
        for(auto [w,l]:runs){c[l]+=w;n+=w;}
        assert(n&&n<=900000);
        std::exclusive_scan(c.begin(),c.end(),c.begin(),0u);
        dir.assign((n+63)/64,{});
        tab.clear();tab.reserve(runs.size());
        u x=0;
        for(auto [w,l]:runs){
            tab.push_back({x+w+(l<<24),c[l]-x});c[l]+=w;x+=w;
            dir[(x-1)>>6].endings|=wide(1)<<((x-1)&63);
        }
        u s=0;for(auto&d:dir){d.count=s;s+=std::popcount(d.endings);}
        assert(s==tab.size());
    }
    u locate(u y)const{
        auto d=dir[y/64];
        return d.count+std::popcount(d.endings&((wide(1)<<(y&63))-1));
    }
};
struct Tile{
    u x,count,previous,spell;
    bool fits(Tile t)const{
        return t.x==x+count&&t.spell==spell&&t.previous==previous+count;
    }
};
using Belt=V<Tile>;
struct Layer{
    u t=0,active=0,pieces=0,letters=0,hits=0,resets=0,marked=0,intervals=0,high=0,bytes=0;
};
struct Name {
    u acount=0,apages=0;
    void set(u a){acount=a;apages=(a+7)/8;}
    u anchor(u i)const{return (i/8)*16+8+(i&7);}
    u spell(u z)const{return (z<apages*16)?(z&7):(z>>30);}
};
struct Stream {
    u low=0,p=0,t=0;
    Name nam;
    Index idx;
    Belt live;
    V<Belt> bank=V<Belt>(256);
    V<b> letters;
    V<Layer> trace;
    void prepare(const V<Input>&r,u primary){
        idx.set(r);p=primary;low=(idx.n+39)/40;
        assert(p<idx.n);nam.set(low+(p>=low));
    }
    // Never inspect L outside the compressed run table. Supply slices
    // with the current depth and an offset in the latest reset layer.
    template<class Sink>void draw(Sink&sink){
        sink.init(nam,idx.n,low,p);
        live.clear();live.push_back({0,low+(p==low),0,0});
        if(p>low)live.push_back({p,1,low,0});
        trace.clear();u n=0;
        for(t=1;!live.empty();t++){
            Layer s;s.t=t;s.active=live.size();
            letters.clear();
            for(auto tile:live){
                u y=tile.x,v=y+tile.count,i=idx.locate(y);
                do{
                    auto r=idx.tab[i++];
                    auto q=std::min(r.bound(),v);auto a=r.letter();
                    auto&f=bank[a];if(f.empty())letters.push_back(b(a));
                    Tile out{y+r.add,q-y,tile.previous+y-tile.x,(tile.spell<<8)|a};
                    if(!f.empty()&&f.back().fits(out))f.back().count+=out.count;
                    else f.push_back(out);
                    s.pieces++;s.letters+=q-y;y=q;
                }while(y<v);
            }
            n+=s.letters;
            live.clear();
            std::sort(letters.begin(),letters.end());
            u phase=t%3;
            sink.begin(t);
            for(u l:letters){
                auto&f=bank[l];s.intervals+=f.size();
                for(auto item:f){
                    auto take=[&](u x,u y,bool root){
                        if(x>=y)return;
                        u at=item.previous+x-item.x,spell=item.spell;
                        if(root||!phase){
                            u e=phase?phase:3;
                            u start=sink.write(x,y,root,at,spell+(e<<24));
                            if(root){s.hits+=y-x;s.resets++;return;}
                            s.marked+=y-x;
                            at=start;spell=0;
                        }
                        Tile z{x,y-x,at,spell};
                        if(!live.empty()&&live.back().fits(z))live.back().count+=z.count;
                        else live.push_back(z);
                    };
                    u x=item.x,y=x+item.count;
                    if(x<low){take(x,std::min(low,y),true);x=low;}
                    if(x<=p&&p<y){take(x,p,false);take(p,p+1,true);x=p+1;}
                    take(x,y,false);
                }
                f.clear();
            }
            s.high=sink.end(t);
            trace.push_back(s);
        }
        assert(n==idx.n);
        sink.finish();
    }
};
struct Direct {
    Program dest;
    Name nam;
    Rack table{4};
    V<u> names,next,due;
    u low=0,primary=0,h=0,head=0,saved=0,iter=0;
    void init(Name a,u n,u l,u p){
        nam=a;low=l;primary=p;h=0;iter=0;saved=0;
        table=Rack(4);
        due.assign(nam.acount,0);
        names.resize(nam.acount);next.clear();
        dest.lines.clear();dest.lines.reserve(n/30+8);dest.lines.resize(nam.apages);
        dest.k=nam.acount;dest.raw=n;
        for(u i=0;i<nam.acount;i++)names[i]=nam.anchor(i);
        dest.start[0]=nam.anchor(std::min(p,low));
    }
    void begin(u t){iter=t;}
    u write(u x,u y,bool reset,u at,u w){
        u start=next.size();
        assert(at+y-x<=names.size());
        if(reset){
            u j=std::min(x,low);
            for(;x<y;x++,at++,j++){
                auto id=nam.anchor(j);
                assert(!due[j]);due[j]=iter;h++;
                auto&page=dest.lines[id>>4].v;
                page[id&7]=w;page[id&15]=names[at];
            }
        }else{
            saved++;
            for(;x<y;x++,at++){
                auto a=table.add(w);u z=a.code+(nam.apages<<4);
                if(a.wrote){
                    if(table.f+nam.apages==dest.lines.size())dest.lines.push_back({});
                    dest.word(z)=w;
                }
                dest.body(z)=names[at];next.push_back(z);
            }
        }
        return start;
    }
    u end(u t){
        u live=names.size()+next.size();
        if(t%3==0){dest.k+=next.size();names.swap(next);next.clear();}
        return live;
    }
    void finish(){
        assert(h==nam.acount);
        head=table.total+h;
        dest.start[1]=dest.body(dest.start[0]);
    }
    u word(u z)const{
        return dest.lines[Rack::link(z)>>4].v[nam.spell(z)];
    }
};
}
