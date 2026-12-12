#include "../pull/pull.hpp"
#include <sstream>
using namespace pull;
using U=uint32_t;
struct Family{
    static constexpr int bits=18;
    int take=0,kind=0;
    U capacity[16]{};
    int number=0;
    int largest()const{return *std::max_element(capacity,capacity+(1u<<take));}
    U bank(U a,U b)const{
        U x=a>>(bits-take),y=b>>(bits-take);
        if(kind==0)return y;
        if(kind==1)return x;
        if(kind==2)return x^y;
        return (x+y)&((1u<<take)-1);
    }
    U left(U a)const{
        U d=1u<<(bits-take);
        return d-(a&(d-1));
    }
    template<class F>void emit(U a,U w,U y,F out){
        while(w){
            U n=w;
            if(kind!=0)n=std::min(n,left(a));
            if(kind!=1)n=std::min(n,left(y));
            U b=bank(a,y),q=capacity[b]++;
            number++;out(a,n,y,b,q);
            a+=n;w-=n;y+=n;
        }
    }
};
struct Audit{
    void reserve(int,int){}
    Family f[4][5];
    Audit(){for(int k=0;k<4;k++)for(int n=0;n<5;n++){f[k][n].take=n;f[k][n].kind=k;}}
    void emit(int a,int w,int y,const Bytes&){
        for(auto &v:f)for(auto&r:v)r.emit(a,w,y,[](auto...){});
    }
    void request(int,int,const Bytes&){}
};
static std::string trial(const Column&col,int i){
    GraphInput a;a.load(col);
    Engine p(a);
    Audit u;auto raw=p.run(u);
    p.verify(col,raw);
    std::ostringstream os;
    for(auto&r:u.f)for(auto&b:r){
        assert(b.number-p.z.closed<=(b.kind>=2?2:1)*((1<<b.take)-1));
        os<<i<<','<<col.n<<','<<p.z.writes<<','<<p.z.closed<<','<<b.kind<<','<<b.take<<','<<b.number<<','<<b.largest()<<'\n';
    }
    return os.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::cout<<"i,n,slots,words,form,b,count,worst\n";
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> rows(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        rows[i]=trial(diag::read(diag::stem(argv[1],i)),i);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}
