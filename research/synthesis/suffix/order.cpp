#include "order.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace directions;
int trials=0,rounds=0;
struct DenseOrder {
    vector<int> next,letter;
    explicit DenseOrder(const Order&o):next(o.n),letter(o.n){
        for(auto s:o.a)for(int k=0;k<s.w;k++){next[s.x+k]=s.y+k;letter[s.x+k]=s.c;}
    }
};
void check(const Order& g,const Order& h,const Book& d){
    auto a=DenseOrder(g),b=DenseOrder(h);
    vector<int> partial(g.n,-1);
    for(int i=0;i<g.n;i++)if(a.next[i]>=i)partial[a.next[i]]=0;
    int j=0;
    for(int i=0;i<g.n;i++)if(partial[i]==0)partial[i]=j++;
    assert(j==h.n);
    for(int i=0;i<g.n;i++)if(partial[i]>=0){
        int x=i,r=b.letter[partial[i]];
        for(;;){
            int q=a.letter[x];
            if(a.next[x]>=x){assert(q==r);break;}
            assert(r>256&&d.rules[r].first==q);
            x=a.next[x];r=d.rules[r].rest;
        }
        assert(b.next[partial[i]]==partial[a.next[x]]);
    }
}
// Check halving at the original paired boundaries, before any
// discretionary bypass or power step at the start of another round.
void audit(const Order& g,const Order& h){
    DenseOrder a(g);
    vector<int> back(g.n),gap(g.n,-1),previous(g.n,-1);
    for(int i=0;i<g.n;i++)back[a.next[i]]=i;
    for(auto s:g.a)for(int k=1;k<s.w;k++){
        gap[s.x+k]=s.y+k;previous[s.y+k]=s.x+k;
    }
    vector<bool> keep(g.n);
    int n=0;
    for(int i=0;i<g.n;i++)if(back[i]<=i){
        int j=i;
        do j=back[j];while(back[j]>j);
        keep[i]=j>=i;n+=keep[i];
    }
    assert(n==h.n);
    for(int i=0;i<g.n;i++)if(keep[i])assert(!keep[a.next[i]]||a.next[i]==i);
    for(int i=1;i<g.n;i++)if(previous[i]<0){
        int k=0,z=0;
        for(int t=i;t>=0;t=gap[t]){++k;z+=keep[t]&&keep[t-1];}
        assert(z<=(k+1)/2);
    }
}
void attempt(const Column& c,const Tape& t,int id=-1,const Bytes& ref={}){
    auto u=ColumnWord::source(t);Dense e(c);
    if(e.period!=c.n)return;
    ++trials;
    Book d;Order g=Order::make(u);g.check(d);
    for(int l=0;g.n>1;l++){
        ++rounds;
        int n=g.n,r=g.r();Profile v;
        if(l){
            auto next=exact(g,d,v);assert(next.n>0);
            g=power(next,d,v);g.check(d);
            if(g.n==1){
                if(id>=0)std::cout<<id<<','<<l<<','<<u.n<<','<<n<<','<<r<<','<<v.charge<<','<<v.skip<<','<<v.powers<<",1,1,0,0,0,0,0,0,0,0,1,1,"<<d.rules.size()-257<<'\n';
                break;
            }
        }
        int size=g.n,num=g.r();
        Sweep forward(d,g);
        auto h=forward.run();h.check(d);
        check(g,h,d);
        h.mirror();
        Sweep backward(d,h);
        auto z=backward.run();z.check(d);
        check(h,z,d);
        z.mirror();
        audit(g,z);
        assert(z.n<=g.n/2);
        auto a=forward.b,b=backward.b;
        if(id>=0)std::cout<<id<<','<<l<<','<<u.n<<','<<n<<','<<r<<','<<v.charge<<','<<v.skip<<','<<v.powers<<','<<size<<','<<num<<','<<a.step+b.step<<','<<a.carry+b.carry<<','<<a.unit+b.unit<<','<<a.split+b.split<<','<<a.ready+b.ready<<','<<std::max(a.peak,b.peak)<<','<<a.longest<<','<<b.longest<<','<<z.n<<','<<z.r()<<','<<d.rules.size()-257<<'\n';
        g=std::move(z);
    }
    Bytes x;d.spell(g.a[0].c,x);assert(int(x.size())==u.n);
    std::rotate(x.begin(),x.begin()+g.o,x.end());
    int i=t.p;
    Bytes z;int last=-1,k=0;
    for(int a:x){
        assert(a==e.f[i]);i=e.psi[i];
        if(k==4){z.insert(z.end(),a,Byte(last));k=0;last=-1;}
        else{k=last==a?k+1:1;last=a;z.push_back(a);}
    }
    if(id>=0)assert(k!=4&&z.size()+4==ref.size()&&std::equal(z.begin(),z.end(),ref.begin()+4)&&crc(z)==t.crc);
}
int main(int argc,char**argv){
    synthetic([](const Column&c){attempt(c,make_tape(c));});
    std::mt19937 gen(713);
    for(int j=0;j<4000;j++){
        Bytes x;int m=2+gen()%46;
        for(int k=2+gen()%70;k;k--)x.insert(x.end(),1+gen()%5,Byte(gen()%m));
        auto c=encode(x);attempt(c,make_tape(c));
    }
    std::cerr<<trials<<" marked single orbits "<<rounds<<" pairs of sweeps including final exact passes\n";
    if(argc<2)return 0;
    std::cout<<"block,level,n,size,runs,d,skip,power,before,active,step,carry,unit,split,ready,peak,flong,blong,after,newruns,grammar\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);
        attempt(read(p),Tape::load(p),i,file(p+".block"));
    }
}
