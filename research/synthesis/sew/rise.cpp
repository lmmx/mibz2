#include "scan.hpp"
#include <random>
using namespace sew;
// At the first negative imbalance of the active letter, follow just
// one logical token. It starts its waiting queue. Three rotations of
// this token suffice to witness an ascending aaaa. The token is never
// needed outside this bucket.
struct Guard {
    Cuts cuts;
    int a=0,i=0,d=0,front=0,visits=0;
    int hit=0,diag=0,test=0,origin=0;
    int initial=0;
    Cuts claimed{};
    explicit Guard(Cuts c):cuts(c){}
    void add(int b,int w){
        while(w){
            while(a<256&&i>=cuts[a+1]){
                ++a;if(a<256){d=claimed[a];front=0;visits=0;}
            }
            int k=std::min(w,cuts[a+1]-i);
            if(b!=a){
                if(d>=0&&d<k){front=0;++origin;}
                d-=k;
            }else{
                ++diag;
                if(!d){++initial;}
                if(d<0&&visits<3){
                    ++test;
                    if(front<k){
                        int turns=1+(k-1-front)/(-d);
                        visits+=turns;front+=turns*(-d);
                        if(visits>=3)++hit;
                    }
                    front-=k;
                }
            }
            claimed[b]+=k;i+=k;w-=k;
        }
    }
};
uint64_t laps=0,active=0,checked=0,maps=0,conflicts=0;
void word(const Bytes& x){
    int ref[2]={0,1};
    for(int j=0,h;j<int(x.size());j=h){
        h=j+1;
        while(h<int(x.size())&&x[h]==x[j])++h;
        int r=(h-j)%5;
        for(int& v:ref)v=r==0?v:r==4?!v:0;
    }
    for(int f=0;f<2;f++){
        int k=f?4:0,prev=-1;
        for(int c:x){
            if(k==4){k=0;prev=-1;}
            else{k=prev==c?k+1:1;prev=c;}
        }
        assert(ref[f]==(k==4));++maps;
    }
    conflicts+=ref[0]!=ref[1];
}
void block(const Column& c,int id=-1){
    Guard q(counts(c));
    for(auto t:c.runs)q.add(t.symbol,t.len);
    Dense d(c);
    std::array<bool,256> seen{};
    int wins=0,m=0;
    for(int j=0;j<c.n;j++){
        int x=j;bool good=true;
        for(int k=0;k<4;k++){good&=d.f[j]==d.f[x];x=d.psi[x];}
        if(good&&d.f[j]<d.f[x]){seen[d.f[j]]=true;++wins;}
        m+=d.f[j]<d.f[d.psi[j]];
    }
    // A fixed point in the middle of a bucket is an allowed equality,
    // never an ascending witness.
    assert(q.hit==std::count(seen.begin(),seen.end(),true));
    ++checked;active+=wins;
    if(d.period==c.n){
        ++laps;
        // On any full lap a pending incoming state at a strict rise
        // would witness an ascending quartet, also across a primary cut.
        if(!wins){
            int prev=-1,k=0;
            for(int j=0,x=c.primary;j<c.n;j++,x=d.psi[x]){
                int a=d.f[x];
                if(k==4){assert(a<=prev);k=0;prev=-1;}
                else{k=a==prev?k+1:1;prev=a;}
            }
        }
    }
    if(id>=0)std::cout<<id<<','<<c.n<<','<<c.runs.size()<<','<<q.diag<<','<<q.test<<','<<q.origin<<','<<q.initial<<','<<q.hit<<','<<wins<<','<<m<<'\n';
}
int main(int argc,char** argv){
    for(int n=1;n<=18;n++)for(int j=0;j<(1<<n);j++){
        Bytes x;for(int i=0;i<n;i++)x.push_back((j>>i)&1);
        word(x);if(n<=16)block(from(x,0));
    }
    std::mt19937 g(318);
    for(int j=0;j<5000;j++){
        Bytes x;
        for(int k=1+g()%100;k;k--)x.insert(x.end(),1+g()%40,Byte(g()%(1+j%10)));
        block(from(x,0));word(x);
        if(j<1200)block(encode(x));
    }
    for(int a=2;a<=4;a++)for(int n=1,k=a;n<=8;n++,k*=a){
        if(k>100000)break;
        for(int j=0;j<k;j++){
            Bytes x;for(int i=0,t=j;i<n;i++,t/=a)x.push_back(t%a);
            block(from(x,0));
        }
    }
    std::cerr<<checked<<" checks "<<laps<<" full laps "<<active<<" rising quartets "<<maps<<" word entries "<<conflicts<<" nonconstant\n";
    if(argc<2)return 0;
    std::cout<<"block,n,runs,diagonal,tests,starts,fixed,hit,wins,rises\n";
    for(int i=0;i<431;i++)block(read(stem(argv[1],i)),i);
}
