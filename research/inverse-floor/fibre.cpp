#include "fibre.hpp"
using namespace boundary;
struct Test:Raw{
    u n=0;
    Bytes word,prev,decoded;
    V<u> times;
    void basis(const Bytes&data){
        assign(data);n=l.size();times.resize(n);
    }
    void spell(u x,Bytes&w){
        w.clear();
        do{x=psi[x];w.push_back(l[x]);}while(!in[x]);
    }
    void verify(const First&f){
        if(!select(f))return;
        prev.clear();u target=0;
        for(u x=0;x<n;x++){
            spell(x,word);
            auto y=x;for(u j=0;j<word.size();j++)y=psi[y];
            if(x){
                int d=f.compare(prev,word);
                assert(d<0||(d==0&&target<y));
            }
            target=y;word.swap(prev);
        }
    }
    void exhaustive(){
        wide count=0,full=0,safe=0;
        for(u k:{2u,3u})for(u width=1,max=k;width<=(k==2?11u:7u);width++,max*=k){
            Bytes val(width);
            for(u x=0;x<max;x++){
                for(u j=0,a=x;j<width;j++,a/=k)val[j]=b(a%k);
                basis(val);if(!single())continue;
                u types=1;
                for(u b:rules.alphabet)types*=2*rules.h[b];
                for(u t=0;t<types;t++){
                    First f;u w=t;
                    for(u b:rules.alphabet){
                        u size=rules.h[b],v=w%(2*size);
                        w/=2*size;
                        auto cut=v%size;
                        f.table[b]={v>=size,rules.at(b,rules.c[b]+cut)};
                    }
                    verify(f);count++;full+=std::count(in.begin(),in.end(),b(1))>0;
                }
                for(u q=0;q<=width;q++)for(bool tail:{false,true}){
                    auto f=rules.policy(2,tail,q);
                    verify(f);safe++;
                    for(u x=0;x<n;x++)if(in[x]){
                        assert(l[x]!=l[psi[x]]);
                        u z=x,j=0;while(j<4&&l[z]==l[x]){j++;z=lf[z];}
                        assert(j<4);
                    }
                }
            }
        }
        std::cerr<<count<<" distinct choices including "<<full<<" nonempty and "<<safe<<" safe profiles\n";
    }
    void census(u i,const Block&z,const Lap&l0,u style,bool tail){
        auto f=rules.policy(style,tail,(n+39)/40);
        u a=select(f),fallback=a?0:n;
        if(!a){in[z.p]=1;a=1;}
        u equal=0,bad=0,pending=0,inside=0,singletons=0,words=0,stored=0,unique=0,vis=0,ordered=0;
        u target=0,prior=0,frequency=0,calls=0,depth=0,home=0,cut=0,rank=0;
        prev.clear();
        for(u x=0;x<n;x++)if(in[x]){
            u y=x;
            word.clear();
            do{
                if(y==z.p){home=x;cut=word.size();}
                y=psi[y];word.push_back(l[y]);vis++;
            }while(!in[y]);
            auto d=word.size();
            if(!fallback){
                if(l[x]==word.front()){
                    equal++;assert(style==0);
                    assert(d==1||in[lf[x]]);
                }
                u t=x,q=0;while(q<4&&l[t]==l[x]){t=lf[t];q++;}
                if(q==4){pending++;assert(style<2);}
            }
            if(d==1)singletons++;
            if(l[x]==word.front()&&style&&!fallback)bad++;
            int cmp=prev.empty()||fallback?-1:f.compare(prev,word);
            assert(cmp<=0);
            if(cmp<0){
                if(frequency==1)unique+=prev.size();
                frequency=0;words++;stored+=d;
                for(u j=4;j<d;j++)if(word[j-4]==word[j-3]&&word[j-4]==word[j-2]&&word[j-4]==word[j-1])inside++;
                rank++;
            }else{assert(target<y);ordered++;}
            word.swap(prev);target=y;prior=x;frequency++;
            depth=std::max(depth,u(d));
        }
        if(frequency==1)unique+=prev.size();
        assert(prior<n&&vis==n&&words==rank&&a==ordered+words&&!bad);
        // Verify every local parse, including the two primary pieces.
        if(style==2){
            decoded.clear();u at=home,r=0;
            auto part=[&](u x,u start,u stop){
                u h=0,c=256;
                for(u j=0;j<stop;j++){
                    x=psi[x];
                    if(j<start)continue;
                    u v=l[x];assert(v==l0.raw[r++]);
                    if(h==4){
                        decoded.insert(decoded.end(),v,b(c));
                        calls++;h=0;c=256;
                    }else{
                        decoded.push_back(b(v));h=v==c?h+1:1;c=v;
                    }
                }
                assert(h!=4);
            };
            do{
                u x=at,d=0;
                do{x=psi[x];d++;}while(!in[x]);
                part(at,at==home?cut:0,d);at=x;
            }while(at!=home);
            part(at,0,cut);
            assert(decoded==l0.decoded&&r==n);
        }
        std::cout<<i;
        for(u q:{u(tail),style,n,a,fallback,singletons,equal,pending,inside,words,stored,unique,depth,calls,cut})std::cout<<'\t'<<q;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);Test t;t.exhaustive();
    std::cout<<"i\ttail\tstyle\tn\ta\tfallback\tone\tequal\tpending\tinside\twords\tstored\tunique\tdepth\tcalls\tcut\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        t.basis(z.l);assert(t.single()&&t.psi==l.psi);
        for(u s=0;s<3;s++)for(bool b:{false,true})t.census(i,z,l,s,b);
    });
}
