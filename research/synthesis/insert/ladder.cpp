#include "ladder.hpp"
#include <random>
using namespace ladder;
int main(){
    std::cout<<"m,n,r,mode,sel,R,records,extended,excess,steps,largest,recur,width,words\n";
    std::mt19937 g(4523);
    for(int m=2;m<=736;m=m<24?m+1:m<384?m*2:736+(m==736)){
        Column c=make(m);ColumnWord u=ColumnWord::source(anonq::make_tape(c));
        for(int sel=0;sel<=1;sel++){
            vector<char> mask;
            for(auto v:u.runs)mask.push_back(sel||!v.a);
            Section s(u,mask);
            Bytes gold;Dense a(c);int x=0;
            for(int i=0;i<c.n;i++){gold.push_back(a.f[x]);x=a.psi[x];}
            for(int z=0;z<4;z++){
                auto w=s.w;
                if(z==1)std::shuffle(w.begin(),w.end(),g);
                if(z==2||z==3)std::stable_sort(w.begin(),w.end(),[&](Wire a,Wire b){return z==2?a.w>b.w:a.w<b.w;});
                Census r(c.n,w);Builder h(c.n);
                for(auto e:w){bool ok=h.add(e);assert(ok);}
                auto v=h.b;
                assert(r.cost+int(w.size())==v.step);
                if(z==2&&m>=24)assert(r.cost>m*m/30);
                if(!sel)assert(!v.inside);
                auto table=h.table();
                vector<int> idx(h.m);
                for(int i=0;i<int(table.size());i++)for(int j=0;j<table[i].w;j++)idx[table[i].l+j]=i;
                int p=s.root;Bytes result;
                for(int i=0;i<h.m;i++){
                    auto y=table[idx[p]];if(y.word)h.book.spell(y.word,result);
                    int f=p-y.l+y.f;result.push_back(s.terminal[f]);p=s.queue[f];
                }
                assert(result==gold&&p==s.root);
                std::cout<<m<<','<<c.n<<','<<c.runs.size()<<','<<z<<','<<sel<<','<<w.size()<<','<<r.both<<','<<r.with<<','<<r.cost<<','<<v.step<<','<<v.widest<<','<<v.inside<<','<<v.feedback<<','<<h.book.rules.size()-257<<'\n';
            }
        }
    }
}
