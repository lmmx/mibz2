// Include the actual wide-policy constructor to fix all tie conventions.
#define main weave_main
#include "../../pair_transport/followup/weave.cpp"
#undef main
#include <set>

struct Check {
    V psi, R, f;
    vector<string> word;
    set<int> M;
    map<int,int> gap;
    Check(string L,int primary) {
        int n=int(L.size()),period=0;
        auto text=direct(L,primary,period);
        check(period==n);
        Stats m;m.depth=1;
        auto runs=encode_runs(L);
        check(decode(runs,primary,m)==text);
        Geometry geo(runs,m,primary);
        int chords=0,active=0;
        auto phase=phases(geo.s,geo.overlay(),"wide",chords,active);
        for(size_t i=0;i<geo.s.size();++i) {
            auto a=geo.s[i];
            for(int j=0;j<a.length;++j) {
                int x=a.start+j;
                check(x==int(psi.size()));
                psi.push_back(a.image+j);
                if(j+1<a.length && (x&1)==phase[i]) M.insert(x);
            }
        }
        V rank(n,-1);
        int x=0;
        for(auto a:runs) for(int i=0;i<a.len;++i,++x)
            if(x==primary || a.len<=16) {rank[x]=int(R.size()); R.push_back(x);}
        for(int y:R) {
            string w;
            do {y=psi[y];w+=L[y];} while(rank[y]<0);
            f.push_back(rank[y]);word.push_back(w);
        }
        for(int i=0;i+1<int(R.size());++i) {
            if(f[i+1]==f[i]+1 && word[i]==word[i+1]) {
                check(word[i].size()==1); // literal, so code equality is exact here
                gap[i]=f[i];
            }
        }
    }
    bool intact(int x) const {
        return M.count(x) && psi[x+1]==psi[x]+1 && M.count(psi[x]);
    }
};

int main() {
    Check loss("baab"+string(17,'a'),0);
    check(loss.R==V({0,1,2,3}) && loss.intact(2) && loss.psi[2]==4);
    check(loss.word[2]==string(9,'a')+"b" && loss.word[3]==string(8,'a')+"b");
    check(!loss.gap.count(2));
    Check gain("b"+string(17,'a')+"baaa",19);
    check(gain.R==V({0,18,19,20,21}) && gain.gap.at(3)==0);
    check(gain.word[3]=="b" && gain.psi[20]==0 && gain.psi[21]==18);
    Check cut("bbbaaaa",6);
    check(cut.M==set<int>({0,2,4}));
    check(cut.gap.at(4)==0 && cut.gap.at(0)==3 && cut.intact(4) && !cut.intact(0));
    Check clash("baaaa",4);
    check(clash.gap.at(0)==1);
    cout<<"4 primitive columns, wide phases and retained gaps verified\n";
}
