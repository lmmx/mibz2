#include "circle.hpp"
#include <random>
#include <iostream>
#include <set>
namespace bank {
struct Slot {int u,i;};
long long trials=0,words=0,letters=0,takes=0,repeats=0,proper=0;
int peak=0;
void test(const vector<Word>& w){
    Greedy g(w);auto& a=g.bank;assert(a.check(w)&&a.linear().check(w));
    vector<int> freq(6);
    for(auto& z:a.tape)for(auto j:z)++freq[j];
    ++trials;words+=w.size();letters+=g.stats.letters;takes+=a.size();
    for(auto z:a.map)if(z.len){repeats+=z.len>int(a.tape[z.id].size());}
    for(auto z:g.amount)proper+=z>0;
    // Independent containment scan.
    vector<vector<Slot>> occ(6);
    for(int i=0;i<int(w.size());i++){
        if(w[i].empty())continue;
        bool live=true;
        for(int j=0;j<int(w.size());j++)if(j!=i&&(w[j].size()>w[i].size()||(i>j&&w[j]==w[i]))){
            if(std::search(w[j].begin(),w[j].end(),w[i].begin(),w[i].end())!=w[j].end())live=false;
        }
        assert(live==(g.next[i]!=-1));
        if(live)for(int j=0;j<int(w[i].size());j++)occ[w[i][j]].push_back({i,j});
    }
    // Each distinct site a of a surviving demand has a left and
    // right extent. A shared position must preserve both.
    for(int c=0;c<6;c++)if(!occ[c].empty()){
        int m=occ[c].size();
        vector<vector<int>> adj(m);
        for(int i=0;i<m;i++)for(int j=0;j<m;j++){
            auto x=occ[c][i],y=occ[c][j];auto& u=w[x.u];auto& v=w[y.u];
            if(x.i<=y.i||int(u.size())-x.i>=int(v.size())-y.i)continue;
            if(std::equal(u.begin()+x.i-y.i,u.end(),v.begin()))adj[i].push_back(j);
        }
        vector<int> right(m,-1),seen(m,-1);int q=m;
        for(int i=0;i<m;i++){
            auto find=[&](auto self,int x)->bool{
                for(int j:adj[x])if(seen[j]!=i){
                    seen[j]=i;
                    if(right[j]<0||self(self,right[j])){right[j]=x;return true;}
                }
                return false;
            };
            q-=find(find,i);
        }
        assert(freq[c]==q);peak=std::max(peak,q);
    }
}
}
int main(){
    using namespace bank;
    vector<Word> all;
    for(int i=1;i<16;i++){
        Word w;
        for(int j=i;j>1;j>>=1)w.push_back(j&1);
        all.push_back(w);
    }
    for(int k=0;k<(1<<int(all.size()));k++){
        vector<Word> w;
        for(int j=0;j<int(all.size());j++)if(k>>j&1)w.push_back(all[j]);
        test(w);
    }
    std::mt19937 deck(964);
    for(int i=0;i<80000;i++){
        int n=1+deck()%10,sig=1+deck()%6;
        vector<Word> w(n);
        for(auto& v:w){
            if(deck()%7==1)v=w[deck()%n];
            int l=deck()%13;
            for(int j=0;j<l;j++)v.push_back(deck()%sig);
        }
        test(w);
    }
    std::cout<<trials<<" cases, "<<words<<" words, "<<letters<<" letters, "<<takes<<" stored, "<<proper<<" positive overlaps, "<<repeats<<" extended by periods, peak width "<<peak<<"\n";
}
