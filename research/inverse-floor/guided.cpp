#include "circle.hpp"
#include <fstream>
#include <sstream>
using namespace switches;
// Suppress everything except the selected pairs, following the
// original path through the others. The sorted list is exactly the
// succession of vertices of a tour, with unit root at either end.
u volume(std::span<const Switch>v){
    int m=v.size();assert(m&&m<=21);
    std::array<std::pair<u,int>,42> seq;
    for(int i=0;i<m;i++){
        seq[2*i]={v[i].lo,i};seq[2*i+1]={v[i].hi,i};
    }
    std::sort(seq.begin(),seq.begin()+2*m);
    int64_t l[21][21]{};
    for(int i=0;i<m;i++)l[i][i]=2;
    for(int i=1;i<2*m;i++)--l[seq[i-1].second][seq[i].second];
    int64_t prev=1;
    // Principal minors count directed forests, at most 2^m.
    for(int i=0;i<m-1;i++){
        int64_t p=l[i][i];assert(p>0&&p<=(1<<m));
        for(int j=i+1;j<m;j++)for(int k=i+1;k<m;k++)
            l[j][k]=(l[j][k]*p-l[j][i]*l[i][k])/prev;
        prev=p;
    }
    assert(l[m-1][m-1]>0&&l[m-1][m-1]<=(1<<m));
    return l[m-1][m-1];
}
struct Propose{
    u rng=111767u;
    u draw(){rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;return rng;}
    struct Pick{
        Search::Division test;
        V<Switch> pairs;
        u left=0,right=0;
        wide chances()const{return wide(left)*right;}
        bool operator<(const Pick&t)const{
            if(chances()!=t.chances())return chances()>t.chances();
            return test.a<t.test.a;
        }
    };
    u prefer(V<Switch>&v, u trials){
        u m=std::min<u>(21,v.size());V<Switch> best;u high=0;
        for(u k=0;k<trials;k++){
            if(k)for(u i=0;i<m;i++)std::swap(v[i],v[i+draw()%(v.size()-i)]);
            u count=volume(std::span(v).first(m));
            if(count>high){best=v;high=count;}
            if(v.size()==m)break;
        }
        v.swap(best);
        return high;
    }
    V<Pick> suggestions;
    void make(Search&s){
        suggestions.clear();
        V<Switch> in,out,cross;
        for(auto d:s.tests){
            if(d.score<18)continue;
            in.clear();out.clear();cross.clear();
            for(auto v:s.pairs){
                bool lo=d.a<=v.lo&&v.lo<d.b,hi=d.a<=v.hi&&v.hi<d.b;
                if(lo!=hi)cross.push_back(v);
                else (lo?in:out).push_back(v);
            }
            u a=prefer(in,32),b=prefer(out,32);
            Pick p{d,in,a,b};
            p.pairs.insert(p.pairs.end(),out.begin(),out.end());
            p.pairs.insert(p.pairs.end(),cross.begin(),cross.end());
            suggestions.push_back(p);
        }
        std::sort(suggestions.begin(),suggestions.end());
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    std::array<bool,431> miss{};
    std::ifstream f(argv[2]);assert(f);
    std::string line;std::getline(f,line);
    while(std::getline(f,line)){
        std::istringstream in(line);u id;in>>id;wide k=0;
        for(u i=0;i<14;i++){in>>k;assert(in);}
        miss[id]=!k;
    }
    std::cout<<"block\tattempts\tprofiles\tvalid\ta\tb\tbytes\ttail\tin\tout\tmatches\tflips\tselections\n";
    Hidden h;Search s;Propose p;
    each(argv[1],[&](u id,const Block&z,const Lap&l,const Bytes&data){
        if(!miss[id])return;
        auto side=h.project(z,z.symbol,96,false);
        s.init(h,l);p.make(s);
        for(auto&v:p.suggestions){
            s.pairs=v.pairs;
            bool found=s.trial(l,v.test,21,0);
            assert(v.left==s.inside.valid.size()&&v.right==s.outside.valid.size());
            if(found||s.attempts>=12)break;
        }
        std::cout<<id<<'\t'<<s.attempts<<'\t'<<s.profiles<<'\t'<<s.successes;
        for(auto x:{s.a,s.b,u(l.decoded.size()),s.tail,u(s.inside.valid.size()),u(s.outside.valid.size()),s.matches,u(s.solution.size())})
            std::cout<<'\t'<<x;
        std::cout<<'\t';
        bool gap=false;for(u x:s.solution){if(gap)std::cout<<',';std::cout<<x;gap=true;side[x]^=1;}
        std::cout<<'\n';std::cout.flush();
        if(s.matches){
            Tape v=h.reconstruct(side);Bytes out=data;z.encode(out,v);
            Cursor c{out,z.start};assert(c.marker());Block q;q.parse(c);
            assert(q.end==z.end&&q.bits==z.bits&&q.symbol==v);
            Lap other;other.trace(q);assert(other.decoded!=l.decoded);
        }
    });
}
