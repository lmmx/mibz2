#pragma once
#include "spectrum.hpp"
namespace reach {
// Disjoint closed witnesses to needing at least k+1 bytes each,
// under position-specific additional strips in one lift.
inline int witnesses(const Lap& l,int w) {
    int cnt=0, hi=-1;
    const auto& m=l.marks;
    int k=l.k,n=l.n;
    vector<int> b(m.size());
    unsigned j=0;
    for(unsigned i=0;i<m.size();++i) {
        if(m[i]+k>=n) break;
        if(i<j) continue;
        while(m[j]+k<=m[i]) { hi=std::max(hi,b[j]);++j; }
        b[i]=hi<0 ? m[i] : std::max(m[i],w+hi);
        if(b[i]-m[i]>=k) {
            ++cnt;
            hi=-1;
            j=i+1;
            while(j<m.size() && m[j]<=m[i]+k) ++j;
        }
    }
    return cnt;
}
struct Rescue {
    struct Strip {int a,b,source;};
    vector<Strip> add;
    int bytes=0,touched=0;
    // Make the primary a reset so this can repeat indefinitely.
    // A private strip is a paid extract from the lap, used only
    // at that site. Force a seam at n for this upper construction.
    Rescue(const Lap& l,int w) {
        int n=l.n,k=l.k;
        assert(n>=2*w-1);
        vector<int> y(n+1);
        y[n]=n;
        auto repair=[&](int i,int b) {
            ++touched;
            while(!add.empty() && b>=add.back().a) {
                b=std::max(b,add.back().b);
                add.pop_back();
            }
            add.push_back({i,b,0});
            return add.back().b;
        };
        int j=int(l.marks.size())-1;
        for(int i=n-1;i>=0;--i) {
            while(j>=0 && l.marks[j]>=i) --j;
            int t=j+1==int(l.marks.size()) ? n : std::min(n,l.marks[j+1]+k);
            if(i==0) t=repair(0,2*w-1);
            if(y[t]<=i) {
                int b=t+1;
                while(y[b]<=i) ++b;
                assert(b<=i+w);
                t=repair(i,b);
            }
            y[i]=std::min(i,y[t]-w);
            assert(y[i]>=i-w+1);
            // y need not be monotone during the repair pass. When
            // growing a later strip we have not updated all newly
            // affected points. Re-evaluate once on final intervals.
        }
        assert(y[0]==0);
        for(auto& t:add) {
            t.source=bytes;
            bytes+=t.b-t.a;
        }
    }
    // Recover final y from material available and evaluate cells
    // with an exact comparison. No target bytes are used to choose
    // the instruction or to synthesize either address.
    void verify(const Lap& l,int w) const {
        int n=l.n,k=l.k;
        vector<int> y(n+1),src(n),end(n);
        Bytes bank=l.t.bank;
        int base=int(bank.size());
        for(auto t:add) {
            assert(base+t.source==int(bank.size()));
            bank.insert(bank.end(),l.word.begin()+t.a,l.word.begin()+t.b);
        }
        y[n]=n;
        int j=int(l.marks.size())-1,r=0;
        for(int i=n-1;i>=0;--i) {
            while(j>=0 && l.marks[j]>=i) --j;
            int t=j+1==int(l.marks.size()) ? n : std::min(n,l.marks[j+1]+k);
            src[i]=l.origin[i];
            while(r<int(add.size()) && add[r].a>i) ++r;
            if(r<int(add.size()) && add[r].b>t) {
                t=add[r].b;
                src[i]=base+add[r].source+i-add[r].a;
            }
            end[i]=t;
            y[i]=std::min(i,y[t]-w);
            assert(i-w+1<=y[i] && y[i]<=y[i+1]);
        }
        assert(y[0]==0);
        int a=0,b=0;
        // Check every phase, including over the seam. y(n-1)<=n-W
        // forces the unique next start at n where the seam is met.
        for(int z=0;z<n;++z) {
            while(y[a]<z) ++a;
            while(b<n && y[b]<z+w) ++b;
            assert(a<=z+w-1 && a<=n);
            if(a<n) {
                assert(b<=end[a] && b<=z+2*w-1);
            }
        }
        bank.resize(bank.size()+2*w,0);
        Bytes dst(n+2*w);
        a=0;
        for(int z=0;z<n;z+=w) {
            while(y[a]<z) ++a;
            if(a<n) std::copy_n(bank.begin()+src[a],2*w,dst.begin()+a);
        }
        dst.resize(n);
        assert(dst==l.word);
    }
};
} // namespace reach
