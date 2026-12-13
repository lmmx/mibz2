#pragma once
// Observe the singleton gap replay BEFORE each update. No grouping in the
// replay. Counts refer to regroup.py, with a phase frozen for divmod turns.
struct PortMeter {
    long long initial = 0, P = 0, J = 0, I = 0, Z = 0, R = 0;
    long long crossings = 0, retire = 0, ri = 0;
    long long split_retire = 0, split_zip = 0;
    long long splits() const { return split_retire + split_zip; }
    long long merges() const { return initial + splits() - 2 * Z; }
    long long actions(long long b) const { return b + I + J + Z - R; }

    long long immediate(long long b) const { return b + I + J + Z - crossings; }
    long long internal(long long b) const { return b - retire + I; }
    long long factors() const { return P + retire; }

    template<class Nodes, class List>
    void start(Nodes const& nodes, List const& list) {
        bool prev_port = false;
        for (int i = list.head; i >= 0; i = list.top ? nodes[i].nt : nodes[i].nb) {
            bool port = nodes[i].start || nodes[i].stop;
            initial += port && !prev_port;
            prev_port = port;
        }
    }

    template<class Nodes>
    void before(Nodes const& nodes, int x, int y) {
        auto port = [&](int i) {
            return i >= 0 && (nodes[i].start || nodes[i].stop);
        };
        auto a = nodes[x].w, d = nodes[y].w;
        if (a == d) {
            bool complete = port(x) && port(y);
            Z += complete && !zipping;
            zipping = complete;
            if (complete) {
                // Exactly one unmatched prefix on the last pair of an uneven zip.
                split_zip += port(nodes[x].pt) != port(nodes[y].pb);
            } else if (port(x) || port(y)) {
                ++retire;
                int w = port(x) ? y : x;
                int p = port(x) ? nodes[x].pt : nodes[y].pb;
                // A rotation through an interior can first merge the two
                // port runs across its seam. A port-only lap cannot.
                split_retire += port(p) && !(w == winner && p == first && !interior);
            }
            winner = -1;
            return;
        }
        zipping = false;
        int w = a > d ? x : y;
        int loser = a > d ? y : x;
        int pred = a > d ? nodes[y].pb : nodes[x].pt;
        if (w != winner) {
            winner = w;
            first = loser;
            wrapped = interior = false;
        }
        // The end of the original suffix can be adjacent to a moved port.
        bool seam = pred == first || pred == winner;
        bool full = !port(loser) || !port(pred) || seam;
        P += port(loser);
        I += !port(loser);
        interior |= !port(loser);
        J += port(loser) && full;
        R += wrapped && full;
        ri += wrapped && !port(loser);
        crossings += port(loser) && pred == first && interior && port(pred);
        wrapped |= seam;
    }
private:
    int winner = -1, first = -1;
    bool zipping = false, wrapped = false, interior = false;
};
