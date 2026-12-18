// Replay the ordinary Rust setters with stable scalar node identities. Node zero
// is the sentinel. Link fields stay logically separate as in Layout setters.
#include <map>
#include <set>
using State = std::array<int,6>; // prev0,next0,prev1,next1,width,word
enum Kind { Pop, Insert, Tie, Width, Word, Kinds };
struct Totals {
    long long groups=0, cuts=0, x=0, ties=0, residual=0;
    long long raw[Kinds]{}, publish[Kinds]{}, per_cut[Kinds]{};
    long long overwritten[Kinds]{}, dead[Kinds]{}, restored[Kinds]{};
};
struct First {int old, phase;};
using Writes = std::map<std::pair<int,int>,First>;
struct Trace {
    std::vector<State> a, committed;
    Totals total[2];
    int next_id=257;
    Trace(const std::vector<Node>& nodes,const int* tails): a(nodes.size()+1) {
        for (int side:{0,1}) {
            int p=2*side;
            a[0][p]=tails[side]+1;
            for (size_t i=0;i<nodes.size();i++) {
                auto& v=nodes[i];
                a[i+1][p]=v.prev[side]+1;
                a[i+1][p+1]=v.next[side]+1;
                if (!a[i+1][p]) a[0][p+1]=i+1;
                a[i+1][4]=v.w; a[i+1][5]=v.id;
            }
        }
        committed=a;
    }
    void group(int k,int start,const std::vector<Rule>& rules) {
        Totals& c=total[k>1];
        ++c.groups; c.cuts+=k;
        Writes group;
        std::set<int> retired;
        for (int i=0;i<k;i++) {
            Writes cut;
            int x=a[0][0], y=a[0][2], aw=a[x][4], bw=a[y][4];
            assert(x && y && x!=y);
            Cut ref=scalar.at(start+i);
            assert(ref.w0==aw && ref.w1==bw && ref.x==a[x][5] && ref.y==a[y][5]);
            int s=aw<=bw?0:1, p=2*s;
            int loser=s?y:x, winner=s?x:y;
            c.x+=!s;
            auto put=[&](int n,int f,int val,int phase) {
                auto key=std::make_pair(n,f);
                auto [it,fresh]=group.emplace(key,First{a[n][f],phase});
                if (!fresh) {
                    ++c.overwritten[it->second.phase];
                    it->second.phase=phase;
                }
                auto ins=cut.emplace(key,First{a[n][f],phase});
                ins.first->second.phase=phase;
                ++c.raw[phase]; a[n][f]=val;
            };
            auto unlink=[&](int n,int p,int phase) {
                int prev=a[n][p], next=a[n][p+1];
                put(prev,p+1,next,phase); put(next,p,prev,phase);
            };
            unlink(loser,p,Pop);
            int next=a[winner][p+1];
            put(loser,p,winner,Insert); put(loser,p+1,next,Insert);
            put(winner,p+1,loser,Insert); put(next,p,loser,Insert);
            int id=ref.x+ref.y;
            if (ref.x && ref.y) {
                id=next_id++;
                assert(rules.at(id).x==ref.x && rules.at(id).y==ref.y);
            }
            put(loser,5,id,Word);
            if (aw==bw) {
                ++c.ties; retired.insert(winner);
                unlink(winner,0,Tie); unlink(winner,2,Tie);
            } else put(winner,4,std::abs(aw-bw),Width);
            for (auto [key,first]:cut) {
                auto [n,f]=key;
                if (!retired.count(n) && a[n][f]!=first.old) ++c.per_cut[first.phase];
            }
        }
        for (auto [key,first]:group) {
            auto [n,f]=key;
            assert(committed[n][f]==first.old);
            if (retired.count(n)) ++c.dead[first.phase];
            else if (first.old==a[n][f]) ++c.restored[first.phase];
            else {
                ++c.publish[first.phase];
                committed[n][f]=a[n][f];
            }
        }
        for (auto [key,first]:group) {
            auto [n,f]=key;
            if (!retired.count(n)) assert(committed[n][f]==a[n][f]);
        }
    }
    void finish(const std::vector<Node>& final,const int* tail,int rules,int block) {
        assert(next_id==rules);
        for (int s:{0,1}) {
            int p=2*s, id=committed[0][p], next=0;
            assert(id==tail[s]+1);
            while (id) {
                auto& n=final.at(id-1);
                assert(committed[id][p+1]==next && committed[id][p+1]==n.next[s]+1);
                assert(committed[id][4]==n.w && committed[id][5]==n.id);
                assert(committed[id][p]==n.prev[s]+1);
                next=id; id=committed[id][p];
            }
            assert(next==committed[0][p+1]);
        }
        for (int multi:{0,1}) {
            auto& t=total[multi];
            for (int f=0;f<Kinds;f++) {
                assert(t.raw[f]==t.publish[f]+t.overwritten[f]+t.dead[f]+t.restored[f]);
                std::cout<<block<<','<<multi<<','<<f<<','<<t.groups<<','<<t.cuts<<','<<t.x
                    <<','<<t.ties<<','<<t.residual<<','<<t.raw[f]<<','<<t.per_cut[f]
                    <<','<<t.publish[f]<<','<<t.overwritten[f]<<','<<t.dead[f]<<','<<t.restored[f]<<'\n';
            }
        }
    }
};
