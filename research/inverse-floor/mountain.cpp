// Local path replacements on all columns, including tied rotations.
#include "lchange.hpp"
#include <array>
using Index=std::array<u,16>;
struct State{
    u n=0,h=0;
    wide L=0;
    Index lf{},psi{},cycle{},lcp{};
    u a(u j)const{return (L>>(2*j))&3;}
    void build(u m,wide z){
        n=m;L=z;
        Index cnt{};
        for(u j=0;j<n;j++)cnt[a(j)]++;
        std::exclusive_scan(cnt.begin(),cnt.end(),cnt.begin(),0u);
        for(u j=0;j<n;j++){lf[j]=cnt[a(j)]++;psi[lf[j]]=j;}
        h=0;cycle.fill(inf);
        for(u j=0;j<n;j++)if(cycle[j]==inf){
            u x=j;do{cycle[x]=h;x=lf[x];}while(x!=j);h++;
        }
        for(u j=0;j+1<n;j++){
            u x=j,y=j+1,t=0;
            while(t<n&&a(psi[x])==a(psi[y])){x=psi[x];y=psi[y];t++;}
            lcp[j]=t;
        }
    }
    bool down(u j,u d)const{
        return j+1<n&&lcp[j]>=d&&a(j)!=a(j+1)&&cycle[j]!=cycle[j+1];
    }
    bool same(u i,u j)const{
        return std::minmax(cycle[i],cycle[i+1])==std::minmax(cycle[j],cycle[j+1]);
    }
    State step(u j,u d,int delta)const{
        assert(j+1<n&&a(j)!=a(j+1)&&lcp[j]>=d);
        wide x=a(j)^a(j+1);State t;t.build(n,L^((x*5)<<(2*j)));
        assert(int(t.h)==int(h)+delta);
        for(u i=0;i+1<n;i++)assert((t.lcp[i]>=d)==(lcp[i]>=d));
        return t;
    }
};
struct Check{
    std::array<wide,8> num{};
    void connect(const State&s,u a,u b,u d){
        if(a>b)std::swap(a,b);
        assert(!s.same(a,b)&&s.down(a,d)&&s.down(b,d));
        if(a+1<b){
            num[2]++;
            assert(s.step(a,d,-1).step(b,d,-1).L==s.step(b,d,-1).step(a,d,-1).L);
        }else if(s.a(a)!=s.a(b+1)){
            num[3]++;
            assert(s.step(a,d,-1).step(b,d,-1).step(a,d,1).L==
                   s.step(b,d,-1).step(a,d,-1).step(b,d,1).L);
        }else{
            num[4]++;
            u x=a,y=b+1,len=0;
            while(s.a(x)==s.a(y)){
                x=s.lf[x];y=s.lf[y];assert(y==x+1&&++len<=s.n);
            }
            assert(s.cycle[x]==s.cycle[a]&&s.cycle[y]==s.cycle[b+1]);
            assert(y==x+1&&(y<a||x>b+1));
            connect(s,a,x,d);connect(s,b,x,d);
        }
    }
    void pair(const State&s,u a,u b,u d){
        num[1]++;
        if(!s.same(a,b)){connect(s,a,b,d);return;}
        for(u t=0;t+1<s.n;t++)if(s.down(t,d)&&!s.same(a,t)){
            num[5]++;
            connect(s,a,t,d);connect(s,b,t,d);return;
        }
        num[6]++;
        assert(a+1<b);
        State v=s.step(a,d,-1).step(b,d,1);
        assert(v.L==s.step(b,d,-1).step(a,d,1).L&&v.h==s.h);
        for(u t=0;t+1<v.n;t++)if(v.down(t,d)&&!v.same(a,t)){
            connect(v,a,t,d);connect(v,b,t,d);return;
        }
        std::cerr<<"n "<<s.n<<" L "<<digits(s.L,s.n)<<" h "<<s.h<<" d "<<d<<" a "<<a<<" b "<<b<<"\n";for(u j=0;j<s.n;j++)std::cerr<<j<<" "<<s.a(j)<<" "<<s.cycle[j]<<" "<<s.lcp[j]<<" "<<v.cycle[j]<<"\n";
        assert(false);
    }
    void inspect(const State&s){
        if(s.h<3)return;
        for(u d=0;d<=s.n;d++){
            // Every height along a path between two single laps
            // has connected d-context support. Stop at the first
            // refinement where this is no longer possible.
            Forest components(s.h);
            for(u i=0;i+1<s.n;i++)if(s.lcp[i]>=d)
                components.join(s.cycle[i],s.cycle[i+1]);
            if(components.n!=1){num[7]++;break;}
            bool present=false;
            for(u j=0;j+1<s.n;j++)if(s.down(j,d)){
                for(u i=0;i<j;i++)if(s.down(i,d))pair(s,i,j,d);
                present=true;
            }
            if(!present)break;
            num[0]++;
        }
    }
};
int main(){
    std::cout<<"alphabet\tn\tcolumns\tpeaks\tpairs\tcommutations\tbraids\tlifts\tbridges\topposite\tdisconnect_stop\n";
    for(u f:{2,3}){
        u words=1;
        for(u n=1;n<=(f==2?14:9);n++){
            words*=f;Check c;
            for(u j=0;j<words;j++){
                wide z=0;u v=j;
                for(u i=0;i<n;i++){z=z*4+v%f;v/=f;}
                State s;s.build(n,z);c.inspect(s);
            }
            std::cout<<f<<'\t'<<n<<'\t'<<words;for(auto x:c.num)std::cout<<'\t'<<x;
            std::cout<<std::endl;
        }
    }
}
