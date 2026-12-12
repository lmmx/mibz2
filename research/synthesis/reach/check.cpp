#include "value.hpp"
#include <iostream>
#include <numeric>
#include <random>
using namespace reach;

// Independent finite-state test. Each possible start in each cell is
// a state. Across a common period of stream and grid, compose Boolean
// transition matrices, then ask if there is any cycle. Repeat for all
// inequivalent phase offsets.
bool brute(int w, const vector<int>& len) {
    int n = len.size();
    int g = std::gcd(n, w);
    for (int p = 0; p < g; ++p) {
        vector<unsigned> r(w);
        for (int i = 0; i < w; ++i) r[i] = 1u<<i;
        for (int j = p; j < p + w*n/g; j += w) {
            vector<unsigned> a(w);
            for (int i = 0; i < w; ++i)
                for (int t = 0; t < w; ++t)
                    if (w+t <= i+len[(j+i)%n]) a[t] |= r[i];
            std::swap(a, r);
        }
        for (int t = 0; t < w; ++t)
            for (int i = 0; i < w; ++i)
                if (r[i] & (1u<<t)) r[i] |= r[t];
        bool ok = false;
        for (int t = 0; t < w; ++t) ok |= (r[t]>>t)&1;
        if (!ok) return false;
    }
    return true;
}
bool check(int w, const vector<int>& len) {
    int n = len.size();
    auto d = ends(w,len);
    bool ok = *std::max_element(d.begin(), d.end()) < w;
    assert(ok == brute(w,len));
    if (ok) {
        auto start = [&](int z) {
            int i = z;
            while (i-z < w && i-d[i%n] < z) ++i;
            assert(i < z+w);
            return i;
        };
        for (int z = 0; z < n; ++z) {
            assert(d[(z+1)%n] <= d[z]+1);
            int i = start(z);
            assert(start(z+w) <= i+len[i%n]);
        }
    }
    return ok;
}
int main() {
    int cases = 0, pass = 0;
    for (int n = 1; n <= 10; ++n)
    for (int mask = 0; mask < (1<<n); ++mask)
    for (int w = 2; w <= 7; ++w)
    for (int k = 1; k < w; ++k) {
        vector<int> marks;
        for (int i = 0; i < n; ++i) if ((mask>>i)&1) marks.push_back(i);
        auto e = extra(n,w,k,marks);
        bool feasible = e.empty() || *std::max_element(e.begin(),e.end()) < k;
        for (int b : {2*w-1, 2*w, 3*w+1}) {
            vector<int> len(n,b);
            for (int i = 0; i < n; ++i)
                for (int j = i; j+k-i < b; ++j)
                    if ((mask>>(j%n))&1) { len[i] = j+k-i; break; }
            assert(feasible == check(w,len));
            if (feasible) {
                auto d = ends(w,len);
                for (size_t i = 0; i < e.size(); ++i)
                    assert(d[marks[i]] == w-k+e[i]);
            }
            ++cases;
            pass += feasible;
        }
    }
    std::cout << "cyclic masks " << cases << " pass " << pass << '\n';
    std::mt19937 gen(415);
    cases = pass = 0;
    for (int t = 0; t < 50000; ++t) {
        int n = 1+gen()%21, w = 1+gen()%10, b = w+gen()%(3*w);
        vector<int> len(n,1);
        for (int j = int(gen()%(2*n))+1; j; --j) {
            int a = gen()%n, l = 1+gen()%b;
            for (int i = 0; i < l; ++i)
                len[(i+a)%n] = std::max(len[(i+a)%n],l-i);
        }
        pass += check(w,len);
        ++cases;
    }
    std::cout << "arbitrary periodic intervals " << cases << " pass " << pass << '\n';
}
