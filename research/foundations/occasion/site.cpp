// Optimal filtered small-completion wakeups in the fixed-price WAKE model.
// Trusted integer nanosecond inputs. No floating point comparisons.
#include <bits/stdc++.h>
using namespace std;
using I = long long;
struct Job {
    int scan, work, read, big;
};
struct State {
    int issue = 0, read = 0;
    array<int, 16> take{};
    array<int, 8> expire{};
    auto operator<=>(const State &) const = default;
    State next(const Job &b, int start) const {
        State y;
        y.issue = start + b.scan;
        int end = y.issue + b.work;
        int t = max(end, read);
        assert(start >= issue && start >= take[0] && start >= expire[0]);
        y.read = t + b.read;
        for (int i = 0; i < 15; i++)
            y.take[i] = max(y.issue, take[i + 1]);
        y.take[15] = t;
        int e = b.big ? t : end;
        for (int i = 7; i > 0; i--) {
            int z = max(y.issue, expire[i]);
            y.expire[i] = max(z, e);
            e = min(z, e);
        }
        y.expire[0] = e;
        return y;
    }
    int grant() const { return max(take[0], expire[0]); }
    int ceiling() const {
        int a = grant();
        if (a == issue)
            return a;
        auto it = lower_bound(take.begin(), take.end(), a);
        assert(it != take.end());
        return *it;
    }
    vector<int> choices() const {
        int a = grant(), c = ceiling();
        vector<int> v;
        if (a < c)
            for (int t : expire) {
                if (t >= c)
                    break;
                if (t >= a && (v.empty() || v.back() < t))
                    v.push_back(t);
            }
        v.push_back(c);
        assert(v.front() == a);
        return v;
    }
    bool late(const State &x) const {
        if (issue <= x.issue || read <= x.read)
            return false;
        for (int i = 0; i < 16; i++)
            if (take[i] <= x.take[i])
                return false;
        for (int i = 0; i < 8; i++)
            if (expire[i] <= x.expire[i])
                return false;
        return true;
    }
};
struct Node {
    int prev, pos, time;
};
struct Case {
    int round, n, deadline, slow, amount;
    string cell;
    vector<Job> data;
    vector<State> full;
    I visits = 0;
    int longest = 0;
    bool load() {
        if (!(cin >> cell >> round >> n >> deadline >> slow >> amount))
            return false;
        data.resize(n);
        full.resize(n + 1);
        State a;
        int used = 0;
        for (int i = 0; i < n; i++) {
            auto &b = data[i];
            if (!(cin >> b.scan >> b.work >> b.read >> b.big))
                abort();
            assert(b.scan >= 0 && b.work >= 0 && b.read >= 0 && (b.big == 0 || b.big == 1));
            auto &f = full[i];
            used += f.grant() != f.ceiling();
            full[i + 1] = f.next(b, f.grant());
            a = a.next(b, a.ceiling());
        }
        assert(amount == used && deadline == full[n].take.back() && slow == a.take.back());
        return true;
    }
    // i jobs have been issued. Dates farther back have already been checked.
    bool possible(int i, State s, int mode) {
        int k = i;
        for (;;) {
            auto &b = full[k];
            visits++;
            longest = max(longest, k - i);
            if (s == b)
                return true;
            if (mode == 2 || s.late(b) ||
                ((mode == 1 || k == n) && s.take.back() != b.take.back()))
                return false;
            if (k == n)
                return true;
            s = s.next(data[k], s.grant());
            k++;
        }
    }
    void optimize(int mode, bool local, ostream &witness) {
        I opened = 0, tests = 0, fail = 0, same = 0;
        size_t peak = 0;
        longest = 0;
        visits = 0;
        vector<Node> cert = {{-1, -1, -1}};
        using Pair = pair<int, int>;
        map<State, Pair> dp{{State{}, {0, 0}}};
        const bool report = getenv("REPORT");
        for (int i = 0; i < n; i++) {
            map<State, Pair> q;
            peak = max(peak, dp.size());
            opened += dp.size();
            for (auto &[s, a] : dp) {
                auto v = s.choices();
                int gate = v.back();
                int home = 0;
                if (local && gate > s.issue && i && !data[i - 1].big) {
                    home = max(s.issue + data[i - 1].work, v.front());
                    if (home > gate)
                        v.push_back(home);
                    else
                        assert(find(v.begin(), v.end(), home) != v.end());
                }
                for (int t : v) {
                    int cost = t == gate ? 0 : t == home ? 1 : n + 1;
                    int count = a.first + cost;
                    State y = s.next(data[i], t);
                    tests++;
                    auto it = q.find(y);
                    if (it != q.end()) {
                        same++;
                        if (it->second.first <= count)
                            continue;
                    } else if (!possible(i + 1, y, mode)) {
                        fail++;
                        continue;
                    }
                    int history = a.second;
                    if (cost) {
                        cert.push_back({history, i, cost == 1 ? -t : t});
                        history = cert.size() - 1;
                    }
                    q[y] = {count, history};
                }
            }
            assert(!q.empty());
            if (q.size() > 200000 || cert.size() > 20000000) {
                cerr << "capacity at " << i << " size " << q.size() << " nodes " << cert.size()
                     << endl;
                throw runtime_error("capacity");
            }
            if (report && (i % 100 == 0 || q.size() > 10000))
                cerr << i << ' ' << q.size() << ' ' << peak << ' ' << visits << endl;
            dp.swap(q);
        }
        Pair ans{INT_MAX, -1};
        for (auto &[s, q] : dp) {
            assert(s.take.back() == deadline);
            ans = min(ans, q);
        }
        vector<Node> sol;
        for (int i = ans.second; i; i = cert[i].prev)
            sol.push_back(cert[i]);
        assert(int(sol.size()) == ans.first / (n + 1) + ans.first % (n + 1));
        reverse(sol.begin(), sol.end());
        State p;
        int idx = 0;
        for (int i = 0; i < n; i++) {
            int t = p.ceiling();
            if (idx < int(sol.size()) && sol[idx].pos == i) {
                int u = sol[idx++].time;
                auto v = p.choices();
                if (u < 0) {
                    assert(local && i && !data[i - 1].big && p.issue < v.front() &&
                           -u == max(p.issue + data[i - 1].work, v.front()));
                    u = -u;
                } else
                    assert(u < t && find(v.begin(), v.end(), u) != v.end());
                t = u;
            }
            p = p.next(data[i], t);
            if (mode >= 1)
                assert(p.take.back() == full[i + 1].take.back());
            if (mode == 2)
                assert(p == full[i + 1]);
        }
        assert(p.take.back() == deadline && idx == int(sol.size()));
        if (mode == 2)
            assert(amount == int(sol.size()));
        cout << cell << ' ' << round << ' ' << mode << ' ' << local << ' ' << amount << ' '
             << ans.first / (n + 1) << " " << ans.first % (n + 1) << ' ' << deadline << ' '
             << slow << ' ' << peak << ' ' << opened << ' ' << tests << ' ' << fail << ' '
             << same << ' ' << visits << ' ' << longest << ' ' << cert.size() << endl;
        witness << cell << ' ' << round << ' ' << mode << ' ' << local << ' '
                << ans.first / (n + 1) << " " << ans.first % (n + 1);
        for (auto z : sol)
            witness << ' ' << z.pos << ' ' << z.time;
        witness << endl;
    }
};
int main(int argc, char **argv) {
    if (argc < 2)
        return 1;
    ofstream witness(argv[1]);
    assert(witness);
    int left = argc > 2 ? atoi(argv[2]) : INT_MAX;
    cout << "cell round objective site signals foreign own wake take peak states choices "
            "impossible merged visits longest nodes\n";
    Case z;
    while (left-- && z.load()) {
        for (int m : {2, 1, 0})
            z.optimize(m, true, witness);
    }
}
