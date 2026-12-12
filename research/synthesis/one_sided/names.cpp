#include "trie.hpp"
#include <set>
using namespace words;
int brute(const Solve& s){
    std::set<int> x,y;
    int best=s.x.size()+s.y.size()+1;
    auto visit=[&](auto& f,int j)->void{
        if(int(x.size()+y.size())>=best)return;
        if(j==int(s.words.size())){best=x.size()+y.size();return;}
        const auto& w=s.words[j];
        for(int cut=0;cut<=int(w.p.size());cut++){
            vector<int> a,b;
            for(int i=0;i<cut;i++)if(y.insert(w.q[i]).second)b.push_back(w.q[i]);
            for(int i=cut;i<int(w.p.size());i++)if(x.insert(w.p[i]).second)a.push_back(w.p[i]);
            f(f,j+1);
            for(int u:a)x.erase(u);
            for(int u:b)y.erase(u);
        }
    };
    visit(visit,0);return best;
}
void tiny(){
    int total=0;
    for(int mask=1;mask<(1<<14);mask++){
        if(__builtin_popcount(mask)>5)continue;
        Solve s;
        for(int i=0;i<14;i++)if(mask&(1<<i)){
            vector<int> w;
            for(int j=i+2;j>1;j>>=1)w.push_back(j&1);
            s.insert(w,1+(mask>>(i%4))%7);
        }
        assert(brute(s)==s.solve().matched);++total;
    }
    std::cerr<<"compared "<<total<<" dictionaries with independent cut enumeration\n";
}
int main(int argc,char** argv){
    tiny();if(argc<2)return 0;
    std::cout<<"block,n,mode,m,types,volume,prefix,suffix,min,max_p,rest_s,by_mass,cells,mass_cells,mixed,joins,both\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto t=Tape::load(p);Sizes b;Layout l(t,4096,b);
        Chart o(l.g);assert(o.good);
        for(int mode:{0,1}){
            Solve s;
            int j=0,a=0;
            for(auto h:o.b){
                vector<int> word;
                if(!mode) {
                    word.insert(word.end(),o.bytes.begin()+h.s,o.bytes.begin()+h.s+h.n);
                    s.insert(word,h.w);
                }else{
                    word.push_back(0);
                    word.insert(word.end(),o.bytes.begin()+h.s,o.bytes.begin()+h.s+h.n);
                    for(int r=h.w;r;){
                        while(l.at[a+1]<=j)++a;
                        int w=std::min(r,l.at[a+1]-j);word[0]=a;
                        s.insert(word,w);r-=w;j+=w;
                    }
                }
            }
            int nx=s.x.size(),ny=s.y.size();
            if(!mode)for(int k:{0,1}){
                Tree z(l.g,k,Partition(l.g,k));s.lifts(l.g,z,k);
            }
            assert(nx==s.x.size()&&ny==s.y.size());
            auto z=s.solve();
            std::cout<<i<<','<<l.n<<','<<mode<<','<<l.m<<','<<z.types<<','<<z.volume<<','<<z.n<<','<<z.m<<','<<z.matched<<','<<z.ps<<','<<z.qs<<','<<z.wide<<','<<z.cells<<','<<z.lift<<','<<z.middle<<','<<z.joins<<','<<z.doubles<<'\n';
        }
    }
}
