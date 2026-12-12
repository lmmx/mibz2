#include "differences/demand.hpp"
#include "diagonal/test.hpp"
#include <cmath>

using namespace crossing;

struct Cmd { int lo, hi, dx; };
struct Literal { int lo, hi, byte; };
struct Program {
    int n;
    vector<Cmd> commands;
    vector<Literal> literals;
};

Program program(const Column& c) {
    const auto plan = project(c, counts(c));
    assert(!plan.unfinished);
    crossing::Stats stats;
    Segments segments(c, plan, false, stats);
    Extremal transport(stats);
    assert(transport.run(segments));
    auto& items = transport.items;
    Program p{plan.output, {}, {}};
    int pos = 0, head = stats.root;
    for (size_t i = 0; i < items.size(); ++i) {
        auto& item = items[head];
        item.offset = pos;
        pos += item.width;
        head = item.next;
        const auto& lit = items[head];
        if (lit.height) p.literals.push_back({pos, pos + lit.height, lit.label});
        pos += lit.height;
    }
    assert(pos == p.n && head == stats.root);
    for (size_t i = 0; i < items.size(); ++i) {
        const auto& item = items[head];
        if (item.width) {
            int src = items.at(item.donor).offset + item.add;
            p.commands.push_back({item.offset, item.offset + item.width, src - item.offset});
        }
        head = item.next;
    }
    return p;
}

Bytes initial(const Program& p) {
    Bytes out(p.n, 0xc7);
    for (auto lit : p.literals)
        std::fill(out.begin() + lit.lo, out.begin() + lit.hi, Byte(lit.byte));
    return out;
}

struct Frame { int id, lo, hi, seed_lo, seed_hi, step, next; bool whole; };
struct Replay { long long bytes = 0; int peak = 0; vector<long long> level; };

Replay all_returns(const Program& p, const Bytes& expected) {
    const auto& q = p.commands;
    Bytes out = initial(p);
    vector<int> state(q.size(), 0);
    vector<Frame> stack;
    Replay r;
    auto enter = [&](int i, int l, int h) {
        bool whole = !state[i];
        if (whole) { l = q[i].lo; h = q[i].hi; state[i] = 1; }
        int best = std::abs(q[i].dx) < h-l ? q[i].dx : 0;
        int delta = 0, cover_lo = -p.n, cover_hi = 2*p.n;
        // Compute the common source interval for each successively longer
        // suffix of the stack. Try every matching occurrence, including
        // older ones when the nearest one already gives a usable seed.
        for (int k = int(stack.size()); k-- > 0;) {
            const Cmd& leg = q[stack[k].id];
            delta += leg.dx;
            cover_lo = std::max(leg.lo, cover_lo - leg.dx);
            cover_hi = std::min(leg.hi, cover_hi - leg.dx);
            if (cover_lo >= cover_hi) break;
            if (stack[k].id != i || !delta || std::abs(delta) >= h-l) continue;
            if (cover_lo <= l + std::max(0, -delta) && h - std::max(0, delta) <= cover_hi
                && (!best || std::abs(delta) < std::abs(best))) best = delta;
        }
        const int depth = int(stack.size());
        if (depth == int(r.level.size())) r.level.push_back(0);
        r.level[depth] += h-l;
        r.bytes += h-l;
        r.peak = std::max(r.peak, depth+1);
        stack.push_back({i, l, h, best>0 ? h-best : l, best<0 ? l-best : h, best, 0, whole});
    };
    for (int i = 0; i < int(q.size()); ++i) if (!state[i]) {
        enter(i, q[i].lo, q[i].hi);
        while (!stack.empty()) {
            auto& f = stack.back();
            const int a = f.seed_lo + q[f.id].dx, b = f.seed_hi + q[f.id].dx;
            while (f.next < int(q.size()) && q[f.next].hi <= a) ++f.next;
            if (f.next < int(q.size()) && q[f.next].lo < b) {
                int j = f.next++;
                if (state[j] != 2) enter(j, std::max(a,q[j].lo), std::min(b,q[j].hi));
                continue;
            }
            std::memmove(out.data()+f.seed_lo, out.data()+a, b-a);
            if (f.step > 0)
                for (int x=f.seed_lo-1; x>=f.lo; --x) out[x]=out[x+f.step];
            if (f.step < 0)
                for (int x=f.seed_hi; x<f.hi; ++x) out[x]=out[x+f.step];
            if (f.whole) state[f.id]=2;
            stack.pop_back();
        }
    }
    assert(out == expected);
    return r;
}

struct Hits {
    struct Source { int lo, hi, id; };
    vector<Source> sources;
    vector<int> order, max_end;
    int base = 1;
    explicit Hits(const vector<Cmd>& cmds) : order(cmds.size()) {
        for (int i=0; i<int(cmds.size()); ++i) {
            const Cmd& c=cmds[i];
            sources.push_back({c.lo+c.dx, c.hi+c.dx, i});
        }
        std::sort(sources.begin(), sources.end(), [](auto a, auto b) {
            return std::tie(a.lo,a.id) < std::tie(b.lo,b.id);
        });
        while (base < int(cmds.size())) base *= 2;
        max_end.resize(2*base, -1);
        for (int j=0; j<int(sources.size()); ++j) {
            order[sources[j].id] = j;
            max_end[base+j] = sources[j].hi;
        }
        for (int j=base-1; j; --j) max_end[j]=std::max(max_end[2*j],max_end[2*j+1]);
    }
    int first(int j, int l, int h, int from, int until, int at) const {
        if (h<=from || l>=until || max_end[j]<=at) return -1;
        if (h==l+1) return l;
        int mid=l+(h-l)/2;
        int found=first(2*j,l,mid,from,until,at);
        return found>=0 ? found : first(2*j+1,mid,h,from,until,at);
    }
    int next(int at,int from) const {
        auto end=std::upper_bound(sources.begin(),sources.end(),at,
                                  [](int x,auto s){return x<s.lo;});
        return first(1,0,base,from,int(end-sources.begin()),at);
    }
};

struct TreeWork { long long written=0, queries=0; };
TreeWork reverse_walk(const Program& p,const Bytes& expected) {
    Bytes out=initial(p);
    const Hits hits(p.commands);
    TreeWork w;
    for (auto lit:p.literals) for (int root=lit.lo; root<lit.hi; ++root) {
        int x=root,from=0;
        while (true) {
            ++w.queries;
            int k=hits.next(x,from);
            if (k>=0) {
                const Cmd& cmd=p.commands[hits.sources[k].id];
                int child=x-cmd.dx;
                assert(cmd.lo<=child && child<cmd.hi);
                out[child]=out[x];
                ++w.written;
                x=child;from=0;
            } else {
                if (x==root) break;
                auto it=std::upper_bound(p.commands.begin(),p.commands.end(),x,
                                          [](int pos,Cmd c){return pos<c.lo;})-1;
                assert(it->lo<=x && x<it->hi);
                x+=it->dx;
                from=hits.order[it-p.commands.begin()]+1;
            }
        }
    }
    long long nonliteral=0;
    for (auto c:p.commands) nonliteral+=c.hi-c.lo;
    assert(w.written==nonliteral && w.queries==p.n+nonliteral && out==expected);
    return w;
}

void fibonacci(int k,int n,int d) {
    const int s=k%2 ? d : n-d;
    assert((1LL*s*d+1)%n==0);
    Bytes l(s,1); l.resize(n,0);
    const auto c=from(l,0);
    Dense dense(c);
    auto expected=dense.scalar(0);
    assert(c.runs.size()==2 && dense.period==n && expected && int(expected->size())==n);
    const Program p=program(c);
    assert(p.commands.size()==2 && p.literals.size()==3);
    auto a=p.commands[0], b=p.commands[1];
    assert(a.lo==1 && a.hi==n-d-1 && a.dx==d);
    assert(b.lo==n-d && b.hi==n-1 && b.dx==d-n);
    const auto guarded=all_returns(p,*expected);
    const auto rev=reverse_walk(p,*expected);
    for (int j=0; 8LL*(j+1)*8*(j+1)<=n; ++j)
        assert(guarded.level.at(j+1)*8LL*(j+1)>=n);
    std::cout<<k<<','<<n<<','<<s<<','<<d<<','<<guarded.bytes<<','<<guarded.peak
             <<','<<rev.written<<','<<rev.queries<<'\n';
}

int main(int argc,char** argv) {
    int tiny=0;
    synthetic([&](const Column& c) {
        Dense d(c);
        if (d.period!=c.n) return;
        auto e=d.scalar(c.primary);
        if (!e) return;
        auto p=program(c);
        all_returns(p,*e);
        reverse_walk(p,*e);
        ++tiny;
    });
    std::cout<<"primitive marked scalar cases checked: "<<tiny<<'\n';
    std::cout<<"k,rows,s,d,guarded_copied,peak_frames,reverse_copied,reverse_queries\n";
    vector<int> f{0,1};
    for (int k=2;k<=24;++k) {
        f.push_back(f[k-1]+f[k-2]);
        if (k>=8) fibonacci(k,f[k],f[k-2]);
    }
    if (argc==2) {
        std::cout<<"block,output,commands,copied,queries,crc\n";
        long long total_output=0, total_commands=0, total_written=0, total_queries=0;
        for (int block=0; block<431; ++block) {
            const auto name=stem(argv[1],block);
            const auto c=read(name);
            auto ref=file(name+".block");
            Bytes expected(ref.begin()+4,ref.end());
            assert(crc(expected)==c.crc);
            auto p=program(c);
            auto w=reverse_walk(p,expected);
            total_output+=p.n; total_commands+=p.commands.size();
            total_written+=w.written; total_queries+=w.queries;
            if (block==0 || block==1 || block==41 || block==108 || block==158)
                std::cout<<block<<','<<p.n<<','<<p.commands.size()<<','<<w.written<<','<<w.queries<<','<<c.crc<<'\n';
        }
        std::cout<<"431 CRC-checked blocks,"<<total_output<<','<<total_commands<<','<<total_written
                 <<','<<total_queries<<'\n';
    }
}
