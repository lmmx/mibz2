#include "states.hpp"
using namespace acts;
using std::cout;
int main(int argc,char**argv) {
    if(argc!=2)return 1;
    cout<<"block,table,count,symbols,raw,shape,end,digits,groups,letters,small,cover16,bits,maxdepth,ports,cover8,edges,twodeep\n";
    for(int block=0;block<431;block++){
        Block b(argv[1],block);
        std::set<int> active(b.which.begin(),b.which.end());
        for(int id:active){
            auto& t=b.trees[id];
            Trie p(t);
            int end=p.reduce([&](int s){return s==t.end();}).size();
            int digits=p.reduce([&](int s){return s==t.end()?3:std::min(2,s);}).size();
            int groups=p.reduce([&](int s){return s==t.end()?2:int(s>=2);}).size();
            int small=p.reduce([&](int s){return s==t.end()?10:std::min(9,s);}).size();
            auto q=p.reduce([](int){return 0;});
            int count=b.which.size(),n=0,bits=0,height=0;
            vector<int> freq(q.size());
            for(int i=0;i<int(b.code.size());i++)if(b.which[i/50]==id){
                int a=b.code[i];++n;
                int h=q.name[0];
                for(int j=t.lengths[a];j-->0;) {
                    ++freq[h];++bits;
                    h=q.arcs[h][(t.codes[a]>>j)&1];
                    assert((h<0)==(!j));
                }
                height=std::max(height,t.lengths[a]);
            }
            if(n==0)continue;
            std::sort(freq.rbegin(),freq.rend());
            auto freqsum=[&](int k){return std::accumulate(freq.begin(),freq.begin()+std::min(k,int(freq.size())),0);};
            int ports=0,edges=0,two=0;
            for(auto a:q.arcs){ports+=(a[0]<0||a[1]<0);edges+=(a[0]!=a[1]);two+=(a[0]>=0&&a[1]>=0);}
            cout<<block<<","<<id<<","<<count<<","<<n<<","<<p.child.size()<<","<<q.size()<<","<<end<<","<<digits<<","<<groups<<","<<t.end()<<","<<small<<","<<freqsum(16)<<","<<bits<<","<<height<<","<<ports<<","<<freqsum(8)<<","<<edges<<","<<two<<"\n";
        }
    }
}
