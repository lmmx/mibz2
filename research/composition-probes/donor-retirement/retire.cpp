// Trusted validated archive. The allocator sees only the current instruction.
// A separate dense checker may see future references.
#define TRACE_MASS
#include "record.hpp"
using namespace burst;
using namespace std;

struct Lines {
    struct Entry { u due=0, slot=inf; };
    V<Entry> table;
    V<array<b,64>> cells;
    V<u> spare;
    u live=0, peak=0;
    wide credits=0, debits=0;
    explicit Lines(u n):table((n+63)/64) {}

    void drop(u line) {
        auto &x=table.at(line);
        if (!x.due) {
            assert(x.slot!=inf && live);
            spare.push_back(x.slot);
            x.slot=inf;
            --live;
        }
    }

    // A single piece has at most one source line and one destination line.
    // Write in descending order. The input writer copies only closed ranges.
    void transfer(u dst,u src,u n,u w,b literal,Bytes& audit) {
        const u to=dst/64;
        auto &e=table.at(to);
        if (e.slot==inf) {
            if (spare.empty()) {
                e.slot=cells.size();
                cells.emplace_back();
            } else {
                e.slot=spare.back();
                spare.pop_back();
            }
            peak=max(peak,++live);
        }
        auto &line=cells.at(e.slot);
        assert(n && dst%64+n<=64 && w);
        if (src!=inf) {
            auto &d=table.at(src/64);
            assert(src>=dst+n && src%64+n<=64 && d.slot!=inf);
            assert(wide(d.due)>=wide(n)*w);
            copy_n(cells.at(d.slot).begin()+src%64,n,line.begin()+dst%64);
            d.due-=n*w;
            ++debits;
            if (src/64!=to) drop(src/64);
        } else {
            assert(n==1);
            line.at(dst%64)=literal;
        }
        copy_n(line.begin()+dst%64,n,audit.begin()+dst);
        if (w>1) {
            assert(wide(e.due)+wide(n)*(w-1)<=audit.size());
            e.due+=n*(w-1);
            ++credits;
        }
        if (!(dst%64)) drop(to);
    }
};

void run(const Input& s,u id) {
    Ink a;
    a.setup<false>(s,0);
    a.producer.assign(s.n,inf);
    a.donor.assign(s.n,inf);
    a.write<true>();
    assert(!a.end && a.output==s.truth);
    V<u> future(s.n), owed(s.n), oracle((s.n+63)/64);
    for (u i=0;i<s.n;i++) if (a.donor[i]!=inf) {
        assert(i<a.donor[i] && a.donor[i]<s.n);
        ++future.at(a.donor[i]);
    }
    Lines store(s.n);
    Bytes audit(s.n);
    u next=s.n, live=0, peak=0, copies=0, pieces=0;
    wide area=0, baseline=0, mass=0;
    for (auto [dst,src,len,w] : a.writes) {
        assert(len && dst+len==next);
        next=dst;
        copies+=src!=inf;
        while (len) {
            u n=min(len,1+(dst+len-1)%64);
            if (src!=inf) n=min(n,1+(src+len-1)%64);
            len-=n;
            const u x=dst+len,y=src==inf?inf:src+len;
            // Firstwrite supplies literal bytes. Neither oracle feeds the pool.
            store.transfer(x,y,n,w,src==inf?a.output.at(x):0,audit);
            pieces++;
            if (src==inf) mass+=w;
            for (u j=0;j<n;j++) {
                const u pos=x+j;
                assert(a.donor[pos]==(y==inf?inf:y+j));
                owed[pos]=w-1;
                oracle[pos/64]+=future[pos];
                live+=future[pos]>0;
                assert(bool(owed[pos])==bool(future[pos]));
                if (y!=inf) {
                    const u donor=y+j;
                    assert(owed.at(donor)>=w && future.at(donor));
                    owed[donor]-=w;
                    --oracle[donor/64];
                    if (!--future[donor]) --live;
                    assert(bool(owed[donor])==bool(future[donor]));
                }
            }
            for (u line : {x/64,(y==inf?x:y)/64}) {
                auto e=store.table.at(line);
                assert(bool(e.due)==bool(oracle[line]));
                assert((e.slot!=inf)==(oracle[line]>0 || (line==x/64 && x%64)));
            }
            peak=max(peak,live);
            area+=wide(n)*store.live;
            baseline+=wide(n)*((s.n+63)/64-x/64);
        }
    }
    assert(!next && !live && !store.live && mass==s.n && audit==s.truth);
    assert(store.peak==store.cells.size());
    assert(all_of(owed.begin(),owed.end(),[](u x){return !x;}));
    cout<<id<<'\t'<<s.n<<'\t'<<copies<<'\t'<<a.writes.size()<<'\t'<<pieces
        <<'\t'<<store.debits<<'\t'<<store.credits<<'\t'<<peak<<'\t'<<store.peak
        <<'\t'<<store.peak*64+store.table.size()*4<<'\t'<<area<<'\t'<<baseline<<'\n';
}
int main(int argc,char**argv) {
    assert(argc==3);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    assert(in && ref);
    Input s;
    u id=0;
    wide total=0;
    cout<<"block\tn\tcopies\twrites\tpieces\tdebits\tcredits\tpeak_points\tpeak_lines\tbytes_with_counts\tline_area\tretain_area\n";
    while (s.read(in,ref)) {run(s,id++);total+=s.n;}
    assert(id==431 && total==209706557);
}
