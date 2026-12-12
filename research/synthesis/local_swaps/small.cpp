#include "two.hpp"
using namespace wiring;
using namespace std;
long cases=0,layouts=0,one=0,rights=0,proofs=0,swaps=0;
void compare(UF&x,UF&y){
    int n=x.r.size();
    for(int i=0;i<n;++i)for(int j=0;j<n;++j){
        assert((x.root(i)==x.root(j))==(y.root(i)==y.root(j)));proofs++;
    }
}
void run(Public g){
    int k=g.count(),n=g.size();++cases;
    // Change reference. Do not assume sorted switches make a lap.
    for(int i=0;i<k;i++)if((cases>>i)&1)swap(g.base[g.sw[i].x],g.base[g.sw[i].y]);
    Bytes ref,all(k,1);V p;
    int cycles=g.splice(ref,p);assert(cycles>0);
    auto active=mobile(g,p);
    vector<UF> cmp[2];
    for(auto&v:cmp)for(int j=0;j<4;j++)v.emplace_back(n);
    Bytes found(k);Graph graph(g);
    for(int m=0;m<(1<<k);++m){
        Bytes f(k);for(int i=0;i<k;++i)f[i]=(m>>i)&1;
        V q=g.circuit(f);int u=0,r=0;
        do {r++;u=q[u];}while(u);
        bool lap=r==n;one+=lap;++layouts;
        if(lap){
            assert(mobile(g,q)==active);
            for(int i=0;i<k;++i)found[i]|=f[i]^ref[i];
        }
        for(int x=0;x<n;++x){
            int a=x,b=x;
            for(int j=0;j<4;++j){
                a=p[a];b=q[b];cmp[0][j].merge(a,b);
                if(lap)cmp[1][j].merge(a,b);
            }
        }
        for(int cap=2;cap<=6;cap++){
            int rings,depth,paid;
            auto drop=graph.cut(cap,rings,depth,paid);
            assert(sum(drop)<=paid&&paid*cap<=4*k);
            graph.parts(drop,[&](const V&p,const V&,bool){assert(int(p.size())<=cap);});
            ++rights;
        }
        PairPlan a;vector<U> masks;vector<W> out;
        a.build(g,graph,[&](int i){return f.at(i);});
        a.compile([&](int i){return f.at(i);},masks,out);
        a.audit(g,f,out);
        for(int i:a.selected)f[i]^=1;
        a.compile([&](int i){return f.at(i);},masks,out);
        a.audit(g,f,out);
    }
    assert(active==found);
    for(int l=0;l<2;++l){
        Quotient z(g,p,l?active:all);
        UF u(n);
        for(int j=0;j<4;++j){
            z.step();
            for(int i=0;i<n;++i)u.merge(i,cmp[l][j].root(i));
            compare(z.d,u);
        }
    }
}
void enumerate(Public&g,V&used,int i){
    if(i==g.size()){run(g);return;}
    enumerate(g,used,i+1);
    if(used[i])return;
    for(int j=i+1;j<g.size();++j)if(!used[j]){
        used[j]=1;g.sw.push_back({i,j});
        enumerate(g,used,i+1);
        used[j]=0;g.sw.pop_back();
    }
}
int main(){
    for(int n=1;n<=10;++n){
        Public g;
        for(int i=0;i<n;++i){g.base.push_back((i+1)%n);g.incoming.push_back(i*1301);}
        V used(n);enumerate(g,used,0);
    }
    cout<<"families "<<cases<<" assignments "<<layouts<<" single "<<one<<" caps "<<rights
        <<" comparisons "<<proofs<<"\n";
    for(int j=0;j<32768;++j)if(!(j&(j<<1))){
        alignas(16) Byte x[16];
        _mm_store_si128((__m128i*)x,switches(j));
        for(int i=0;i<16;i++){
            int k=i+int((j>>i)&1)-int(i>0&&((j>>(i-1))&1));assert(x[i]==k);
        }
        ++swaps;
    }
    mt19937 gen(615103);
    int count=0;
    for(int n=11;n<=350;n++)for(int it=0;it<15;it++){
        Public a;V v(n);iota(v.begin(),v.end(),0);shuffle(v.begin(),v.end(),gen);
        for(int j=0;j<n;j++){
            a.base.push_back((j+1)%n);a.incoming.push_back(gen()%65536);
        }
        for(int j=0;j+1<n;j+=2)if(gen()%8)a.sw.push_back({v[j],v[j+1]});
        Bytes f(a.count());
        for(auto&x:f)x=gen()&1;
        PairPlan w;vector<U> m;vector<W> z;
        w.build(a,Graph(a),[&](int k){return f[k];});
        w.compile([&](int k){return f[k];},m,z);
        w.audit(a,f,z);count++;
    }
    cout<<"adjacent masks "<<swaps<<" multi-page controls "<<count<<"\n";
}
