#pragma once
#include "rack.hpp"
namespace rooted {
using namespace racks;
struct Cell {
    u link=0,other=0;
};
struct alignas(64) Page{u v[16];};
struct Program {
    V<Page> lines;
    std::array<u,2> start{};
    u k=0,raw=0;
    u body(u x)const{return lines[Rack::link(x)/16].v[x&15];}
    u word(u x)const{return lines[Rack::link(x)/16].v[x>>30];}
    u& body(u x){return lines[Rack::link(x)/16].v[x&15];}
    u& word(u x){return lines[Rack::link(x)/16].v[x>>30];}
    void save(std::ofstream&out,u i,u crc)const{
        u h[]{i,raw,k,start[0],start[1],u(lines.size()),crc};
        out.write((const char*)h,sizeof(h));out.write((const char*)lines.data(),64*lines.size());
        assert(out);
    }
};
static_assert(sizeof(Page)==64&&sizeof(Cell)==8);
struct Constructor{
    u n=0,low=0,origin=0,k=0,heads=0,limit=4;
    V<Cell> row;
    V<u> seed;
    bool anchor(u x)const{return x<low||x==origin;}
    u root(u i)const{return i<low?i:origin;}
    void load(const Bytes&l,u primary){
        n=l.size();origin=primary;low=(n+39)/40;
        assert(n&&n<=900000&&primary<n);
        std::array<u,256> pos{};
        for(b x:l)pos[x]++;
        std::exclusive_scan(pos.begin(),pos.end(),pos.begin(),0u);
        row.resize(n);
        for(u j=0;j<n;j++)row[j]={pos[l[j]]++|(u(l[j])<<24),0};
        seed.resize(low+u(origin>=low));
        for(u j=0;j<seed.size();j++)seed[j]=row[root(j)].link;
    }
    void discover(){
        // Begin an independent reverse segment at every anchor.
        // Only an anchor can be written before its original LF
        // value is consumed. Those starting values are in seed.
        k=0;u visited=0;
        for(u j=0;j<seed.size();j++){
            u next=root(j),v=seed[j],d=0,w=0;
            for(;;){
                auto x=v&0xfffff;
                assert(x<n&&visited++<n);
                w=(w<<8)|(v>>24);d++;
                auto stop=anchor(x);
                v=row[x].link;
                if(d==3||stop){
                    assert(!row[x].other);row[x]={next,(d<<24)|w};
                    w=d=0;next=x;k++;
                }
                if(stop)break;
            }
        }
        assert(visited==n);
    }
    void assign(Program&t){
        Rack r(limit);t.raw=n;t.k=k;t.lines.clear();
        t.lines.reserve(k/12+1);
        for(auto&z:row)if(z.other){
            auto a=r.add(z.other);
            if(a.wrote){
                if(r.f==t.lines.size())t.lines.push_back({});
                t.word(a.code)=z.other;
            }
            z.other=a.code;
            assert(a.code!=0);
        }
        heads=r.total;assert(t.lines.size()==r.f+1);
        t.start={row[origin].other,row[row[origin].link].other};
    }
    void link(Program&a,u power){
        for(auto z:row)if(z.other){
            auto y=z.link;
            for(u i=1;i<power;i++)y=row[y].link;
            a.body(z.other)=row[y].other;
        }
    }
    void verify(const Program&t,const Lap&l,u power)const{
        Bytes used(t.lines.size()*16,0);
        u seen=0,distinct=0;
        for(u x=0;x<n;x++)if(row[x].other){
            auto id=row[x].other;u i=Rack::link(id),j=Rack::name(id);
            assert(i/16==j/16&&j<i&&i<used.size()&&!used[i]&&used[j]!=1);
            distinct+=used[j]==0;used[i]=1;used[j]=2;
            auto b=t.word(id);u d=b>>24,y=x;assert(d>=1&&d<=3);
            for(u a=0;a<d;a++){
                assert(l.raw[l.when[y]]==((b>>(8*a))&255));
                y=l.psi[y];
                if(a+1<d)assert(!anchor(y)&&!row[y].other);
            }
            assert(y==row[x].link&&row[y].other);
            // This is the reset rule, not just some admissible cover.
            if(d<3)assert(anchor(x));
            if(power==2)y=row[y].link;
            assert(t.body(id)==row[y].other);
            seen++;
        }
        assert(seen==k&&distinct==heads);
    }
};
struct Result{
    Bytes out,raw;
    bool run(const Program&t,u power,u expected){
        auto x=t.start;
        out.clear();raw.clear();
        u crc=~0u,a=256,count=0;
        for(u j=0;j<t.k;j++){
            auto&cur=x[j%power];
            auto b=t.word(cur);cur=t.body(cur);
            u d=b>>24;assert(1<=d&&d<=3);
            for(u r=0;r<d;r++){
                u v=b&255;b>>=8;raw.push_back(v);
                if(count==4){
                    for(u i=0;i<v;i++){out.push_back(a);crc=feed(crc,a);}
                    count=0;a=256;
                }else{
                    out.push_back(v);crc=feed(crc,v);
                    count=a==v?count+1:1;a=v;
                }
            }
        }
        for(u i=0;i<power;i++)assert(x[i]==t.start[(t.k+i)%power]);
        return raw.size()==t.raw&&count!=4&&~crc==expected;
    }
};
}
