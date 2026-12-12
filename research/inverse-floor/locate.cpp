// Linux, x86-64 SysV only. All mappings private to the test.
// No pre-existing mappings are replaced.
#include <algorithm>
#include <array>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <cassert>
#include <random>
#include <vector>
#include <sys/mman.h>
#include <unistd.h>
using u=uint32_t;
using V=std::vector<u>;
using Fn=u(const u*,u,u);
extern "C" Fn absolute,indexed,indexed32,masked;
constexpr u bytes=4u<<20, mask=(1u<<20)-1;
enum Mode:u{Plain,Low,Direct,Alias,Random,Mask,Absolute,End};
Fn* fn[End]{indexed,indexed32,indexed32,indexed32,indexed32,masked,absolute};
const char*name[End]{"plain","low","direct","alias","random","mask","absolute"};
struct Two {
    u*base;u addr;
    Two(){
        int fd=memfd_create("inverse-locate",MFD_CLOEXEC);
        assert(fd>=0&&ftruncate(fd,bytes)==0);
        auto v=mmap(nullptr,bytes*2,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS|MAP_32BIT,-1,0);
        assert(v!=MAP_FAILED&&uintptr_t(v)+bytes*2<(1ULL<<32));
        base=static_cast<u*>(v);addr=u(uintptr_t(v));
        assert(addr%4096==0&&sysconf(_SC_PAGESIZE)==4096);
        for(u i=0;i<2;i++){
            auto p=reinterpret_cast<void*>(uintptr_t(v)+i*bytes);
            // Replace only our own PROT_NONE reservation.
            assert(mmap(p,bytes,PROT_READ|PROT_WRITE,MAP_SHARED|MAP_FIXED,fd,0)==p);
        }
        assert(close(fd)==0);
        for(u i=0;i<bytes/4;i+=1024)base[i]=i+2;
        auto alt=reinterpret_cast<const volatile u*>(uintptr_t(v)+bytes);
        for(u i=0;i<bytes/4;i+=1024)assert(alt[i]==i+2);
    }
    ~Two(){assert(munmap(base,bytes*2)==0);}
};
u view(u m,u i,u value,u addr){
    auto next=value&mask;
    auto tag=value&0xc0000000u;
    switch(m){
        case Plain:case Low:return next;
        case Direct:return next|tag;
        case Alias:return next|tag|(value&(1u<<20));
        case Random:return next|tag|(((i*2654435761u)>>11)&(1u<<20));
        case Mask:return value;
        case Absolute:return addr+4*next;
    }
    std::abort();
}
struct Screen {
    Two region;
    std::mt19937 g{0x1234acfe};
    void run(u id,u first,const V&src,u k,u repeat){
        assert(k&&k<=src.size()&&src.size()<=bytes/4);
        u addr=region.addr;
        // Construct and check one cycle's addressing, including
        // the distribution of aliased pages and tagged words.
        std::array<u,End> pages{},entries{},tagged{},initial{},last{};
        V path(k),seen(src.size(),0);
        auto x=first;
        for(auto&v:path){assert(!seen.at(x));seen[x]=1;v=x;x=src[x]&mask;}
        assert(x==first);
        for(u m=0;m<End;m++){
            V p(2048,0);
            x=initial[m]=m==Absolute?addr+4*first:first;
            for(auto v:path){
                u rel=m==Absolute?(x-addr)/4:m==Mask?x&mask:x&((1u<<30)-1);
                assert((rel&mask)==v&&rel<2*bytes/4);
                if(!p[rel>>10]++)pages[m]++;
                entries[m]+=rel>>20;tagged[m]+=bool(x>>30);
                x=view(m,v,src[v],addr);
            }
            last[m]=x;
            if(m==Mask)last[m]&=mask;
            if(m==Alias||m==Random){
                // Initial cursor omits any incoming colour, include the
                // visited version on repetitions too.
                if(repeat>1&&!p[(last[m]>>10)&2047]++)pages[m]++;
            }
        }
        std::array<u,End> order{0,1,2,3,4,5,6};
        using Clock=std::chrono::steady_clock;
        for(u r=0;r<3;r++){
            std::shuffle(order.begin(),order.end(),g);
            for(auto m:order){
                u*t=region.base;
                for(u i=0;i<src.size();i++)t[i]=view(m,i,src[i],addr);
                if(id==431){
                    auto h=initial[m];
                    for(u j=1;j<=k;j++){
                        h=view(m,path[j-1],src[path[j-1]],addr);
                        if(m==Mask)h&=mask;
                        assert(fn[m](t,initial[m],j)==h);
                    }
                }
                assert(fn[m](t,initial[m],k)==last[m]);
                auto a=Clock::now();
                u final=fn[m](t,initial[m],k*repeat);
                auto ns=std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-a).count();
                assert(final==last[m]);
                std::cout<<id<<'\t'<<r<<'\t'<<name[m]<<'\t'<<k<<'\t'<<repeat<<'\t'
                         <<pages[m]<<'\t'<<entries[m]<<'\t'<<tagged[m]<<'\t'<<ns<<'\n';
            }
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);std::ifstream file(argv[1],std::ios::binary);
    std::cout<<"i\tr\tmode\tk\trepeat\tpages\talias\ttop\tns\n";
    Screen bench;
    V small(2048),perm(2048);
    std::iota(perm.begin(),perm.end(),0u);
    std::shuffle(perm.begin(),perm.end(),bench.g);
    for(u i=0;i<2048;i++)small[perm[i]]=perm[(i+1)%2048]|(bench.g()&~mask);
    bench.run(431,0,small,u(small.size()),4096);
    for(u i=0;i<431;i++){
        u h[4];file.read((char*)h,sizeof(h));assert(file&&h[0]==i);
        u n=h[1],first=h[2],x=first,k=0;
        V src(16*((n+15)/16));
        file.read((char*)src.data(),4*src.size());assert(file);
        for(u left=n;left;){
            u v=src.at(x),d=1+((v>>20)&3);
            assert(d<=3&&d<=left);left-=d;x=v&mask;k++;
        }
        assert(x==first);
        bench.run(i,first,src,k,1);
    }
    assert(file.peek()==EOF);
}
