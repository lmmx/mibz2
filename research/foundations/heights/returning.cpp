#include "checks.hpp"

using namespace valley;
long long tests = 0;
void try_widths(const vector<int> &w, int n) {
    int r = w.size(), p = -1;
    mono::Order o;
    o.n = n;
    for (int i = 0, x = 0; i < r; i++) {
        o.X.push_back(i);
        o.a.push_back({x, 0, w[i], i + 1});
        x += w[i];
        if (w[i] == 1)
            p = i;
    }
    if (p < 0)
        return;
    o.Y = o.X;
    vector<int> h(n);
    do {
        int y = 0;
        for (int i : o.Y) {
            auto &a = o.a[i];
            a.y = y;
            for (int j = 0; j < a.w; j++)
                h[a.x + j] = y++;
        }
        int t = 0;
        for (int j = h[0]; j; j = h[j])
            t++;
        if (t + 1 != n)
            continue;
        tests++;
        zeros::Sweep s(o);
        if (s.report.two) {
            Witness x(o, p);
            x.strict = true;
            zeros::Sweep b(o, x);
            x.audit(b);
            cout << "tested " << tests << " n " << n << " widths";
            for (int j : w)
                cout << ' ' << j;
            cout << " order";
            for (int j : o.Y)
                cout << ' ' << j;
            cout << " h";
            for (int j : h)
                cout << ' ' << j;
            cout << " cut " << p << " events " << s.report.two << endl;
            exit(0);
        }
    } while (next_permutation(o.Y.begin(), o.Y.end()));
}
void search(vector<int> &w, int n, int r, int rest) {
    if (!r) {
        if (!rest)
            try_widths(w, n);
        return;
    }
    for (int j = 1; j <= rest - r + 1; j++) {
        w.push_back(j);
        search(w, n, r - 1, rest - j);
        w.pop_back();
    }
}
int main() {
    vector<int> w;
    for (int n = 4; n <= 10; n++)
        for (int r = 2; r <= n; r++)
            search(w, n, r, n);
}
