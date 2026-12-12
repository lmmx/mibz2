#include "../owners/place.hpp"
namespace own {
struct Compact{
    V<u> literals;
    V<uint64_t> copies;
    Bytes bytes;
    void append(u to,const byte_t*x,u n){
        bytes.insert(bytes.end(),x,x+n);
        while(n){
            u w=std::min(4095u,n);
            literals.push_back(to|(w<<20));to+=w;n-=w;
        }
    }
    explicit Compact(const Flat&plan){
        u n=plan.size;
        assert(n>0&&n<(1<<20));
        Bytes data(n);
        V<uint64_t> ends(n/64+1);
        auto flip=[&](u x){ends[x/64]^=uint64_t(1)<<(x%64);};
        u cursor=0;
        for(auto [to,w]:plan.data){
            while(w){
                u take=std::min(w,n-to);
                flip(to);flip(to+take);
                std::memcpy(data.data()+to,plan.bytes.data()+cursor,take);
                to=0;cursor+=take;w-=take;
            }
        }
        u start=none;
        for(u k=0;k<ends.size();++k)for(uint64_t x=ends[k];x;x&=x-1){
            u j=64*k+__builtin_ctzll(x);
            if(start==none)start=j;
            else {append(start,data.data()+start,j-start);start=none;}
        }
        assert(start==none&&bytes.size()==plan.bytes.size());
        for(auto it=plan.copy.rbegin();it!=plan.copy.rend();++it){
            auto [to,from,len]=*it;
            while(len){
                u w=std::min(len,n-std::max(to,from));
                assert(w&&uint64_t(to+w<=from||from+w<=to));
                copies.push_back((uint64_t(w)<<40)|(uint64_t(from)<<20)|to);
                len-=w;to=plan.add(to,w);from=plan.add(from,w);
            }
        }
    }
    size_t size()const{return 28+4*literals.size()+8*copies.size()+bytes.size();}
    void write(std::ostream&f,const Column&c,u n)const{
        auto word=[&](u x){f.write((char*)&x,4);};
        word(c.crc);word(c.primary);word(c.n);word(n);
        word(literals.size());word(copies.size());word(bytes.size());
        f.write((char*)literals.data(),literals.size()*4);
        f.write((char*)copies.data(),copies.size()*8);
        f.write((char*)bytes.data(),bytes.size());
        assert(f);
    }
};
void build(const Column&c,const Bytes&gold,u index,u k,std::ostream&f){
    auto start=Clock::now();
    Builder b(inputs(c));
    while(b.k<k)b.advance();
    Seed s(c,b,diag::project(c,diag::counts(c)));
    auto begun=Clock::now();auto p=s.mark;
    V<Level> layers;
    auto pref=prefixes<16>(s);
    Net now=s.g;
    for(u i=0;i<4;++i){
        Lift l(now,p);Stops z(l.h,l.pin);
        layers.push_back(assign<16>(now,l,z,pref));
        bool last=z.h.mass==now.mass;
        now=std::move(z.h);p=z.pin;
        if(last)break;
    }
    auto ready=Clock::now();
    Flat plan(s.final);
    bool ok=plan.layout(s,now,p,pref,layers);
    assert(ok);
    auto placed=Clock::now();
    Compact x(plan);
    auto stop=Clock::now();
    x.write(f,c,s.final);
    Bytes check;plan.fill<true>(check);assert(check==gold);
    auto time=[](auto a,auto b){return std::chrono::duration_cast<std::chrono::nanoseconds>(b-a).count();};
    std::cout<<index<<','<<k<<','<<c.n<<','<<s.final<<','<<plan.data.size()<<','<<x.literals.size()<<','<<plan.copy.size()<<','<<x.copies.size()<<','<<x.bytes.size()<<','<<x.size()<<','<<time(start,begun)<<','<<time(begun,ready)<<','<<time(ready,placed)<<','<<time(placed,stop)<<'\n';
}
}
int main(int argc,char**argv){
    using namespace own;assert(argc==3);
    std::ofstream raw(std::string(argv[2])+"/raw.bin",std::ios::binary),u8(std::string(argv[2])+"/order8.bin",std::ios::binary);
    std::cout<<"block,k,n,size,parts,literal,shares,copy,bytes,stored,init_ns,route_ns,layout_ns,normalize_ns\n";
    for(int i=0;i<431;++i){
        auto path=diag::stem(argv[1],i);auto c=diag::read(path);
        if(c.n<65536)continue;
        Bytes gold=diag::file(path+".block");gold.erase(gold.begin(),gold.begin()+4);
        assert(diag::crc(gold)==c.crc);
        build(c,gold,i,0,raw);build(c,gold,i,8,u8);
        std::cout.flush();
    }
}
