#pragma once
// A verifier for III's trusted reorder.bin only. Assertions must stay on.
#include "front.hpp"
#include <numeric>
#ifdef NDEBUG
#error "checks required"
#endif
namespace lead {
using namespace front;
static_assert(sizeof(Slot) == 64);

struct Part {
    u base, size;
    wide digit;
    u place = base;
    u need = 0, level = 1;
    V<u> wait{};
};
struct Link {
    V<Slot> table;
    V<u> id, target;
    V<int> part;
    V<Part> group;
    u hidden = 0, spill = 0, broken = 0, moved = 0, depth = 0;
    static u get(const V<Slot>& s, u x) {
        return s[x/16].a[x%16] & address;
    }
    void put(u x, u y) {
        u& w = table[x/16].a[x%16];
        w = (w & ~address) | y;
    }
    static wide digits(const reorder::Hidden& g, const Slot& s) {
        wide value = 0;
        for (u j=g.t; j--;)
            value = value*fact(g.offset[j+1]-g.offset[j])
                  + reorder::Hidden::rank(s,g.offset[j],g.offset[j+1]);
        return value;
    }
    void classify(const Delivery& d, u line) {
        auto& s = d.s[line];
        if ((s.header()&255) < 248) return;
        hidden++;
        reorder::Hidden g;
        g.unpack(s.header(),s);
        u need = g.explicit_bits(g.prefix);
        if (need <= g.bits()) return;
        spill++;
        u w = need-g.bits();
        assert(w < u(std::bit_width(g.variants)));
        // Only compare the spill bits. A different unrestricted digit can be harmless.
        if ((digits(g,s)^digits(g,table[line])) & ((1ULL<<w)-1)) broken++;
        for (u j=0; j<g.t; ++j) {
            u lo = g.offset[j], hi = g.offset[j+1];
            if (hi-lo == 1) continue;
            for (u p=lo; p<hi; ++p) part[16*line+p] = int(group.size());
            group.push_back({16*line+lo,hi-lo,reorder::Hidden::rank(s,lo,hi)});
        }
    }
    u left = 0, trials = 0;
    wide branches = 0;
    bool valid(const Part& g) const {
        Slot out{};
        for (u j=g.base; j<g.base+g.size; ++j)
            out.a[id[j]%16] = id[target[j]];
        u b0 = g.place%16;
        return reorder::Hidden::rank(out,b0,b0+g.size)==g.digit;
    }
    void assign(Part& g, const std::array<u,16>& a) {
        auto v = g.digit;
        auto x = a;
        for (u j=0; j<g.size; ++j) {
            auto radix = fact(g.size-j-1);
            u at = j+u(v/radix);
            v %= radix;
            assert(at<g.size);
            id[x[at]] = g.place+j;
            for (u h=at; h>j; --h) x[h] = x[h-1];
        }
        assert(!v);
    }
    std::array<u,16> sorted(const Part& g) const {
        std::array<u,16> a{};
        assert(g.size<=a.size());
        for (u j=0; j<g.size; ++j) {
            auto y = g.base+j;
            u p = j;
            while (p && id[target[a[p-1]]]>id[target[y]]) {
                a[p] = a[p-1];
                --p;
            }
            a[p] = y;
        }
        return a;
    }
    // Try all relative orders still possible inside unresolved target parts.
    // Every inter-part comparison is final. A cycle need not be inconsistent.
    V<u> stuck;
    Bytes fixed;
    bool solve(u pos) {
        if (pos==stuck.size()) {
            for (auto h:stuck) if (!valid(group[h])) return false;
            return true;
        }
        auto h = stuck[pos];
        auto& g = group[h];
        auto a = sorted(g);
        V<std::pair<u,u>> ranges;
        for (u lo=0; lo<g.size;) {
            int t = part[target[a[lo]]];
            u hi = lo+1;
            if (t>=0 && !fixed[t]) {
                while (hi<g.size && part[target[a[hi]]]==t) ++hi;
                if (hi>lo+1) {
                    ranges.emplace_back(lo,hi);
                    std::sort(a.begin()+lo,a.begin()+hi);
                }
            }
            lo = hi;
        }
        fixed[h] = 1;
        do {
            assign(g,a);
            ++branches;
            bool settled = true;
            for (auto y:stuck) if (fixed[y]) {
                auto& p = group[y];
                bool ready = true;
                for (u j=p.base; j<p.base+p.size; ++j) {
                    int t = part[target[j]];
                    if (t>=0 && !fixed[t]) ready = false;
                }
                if (ready && !valid(p)) { settled=false; break; }
            }
            if (settled && solve(pos+1)) return true;
            bool more = false;
            for (auto [lo,hi]:ranges)
                if (std::next_permutation(a.begin()+lo,a.begin()+hi)) {
                    more=true;
                    break;
                }
            if (!more) break;
        } while (true);
        fixed[h] = 0;
        return false;
    }
    u swapped = 0;
    // The decoder needs increasing lengths, but equal-length groups can
    // trade places. Retry a full two-group line. No change to decode().
    bool exchange(u line, reorder::Hidden code, const V<u>& todo) {
        if (code.k!=16 || code.t!=2 || code.len[0]!=code.len[1]) return false;
        u cut = code.offset[1];
        if (cut<2 || cut>14) return false;
        u l = 16*line;
        auto& f = group.at(part[l]);
        auto& s = group.at(part[l+cut]);
        f.place = l+16-cut;
        s.place = l;
        for (u j=0; j<16; ++j) id[l+j] = l+(j+16-cut)%16;
        std::swap(code.literal[0],code.literal[1]);
        code.offset[1] = 16-cut;
        reorder::Tape tape;
        tape.put(0,2); // full, two groups
        u desc = (code.offset[1]-1)*factor::choose(4,2)
               + code.triangular(code.num[1])+code.num[2];
        tape.put(desc,std::bit_width(code.shape_choices()-1));
        for (u j=0; j<2; ++j) tape.put(code.literal[j],8*code.len[j]);
        auto head = u(tape.pull(27));
        table[line] = {};
        table[line].top((head>>3<<8)|248|(head&7));
        assert(tape.w>tape.r);
        u w = tape.w-tape.r;
        auto low = tape.pull(w);
        for (wide v=low; v<code.variants && (v-low)>>w<32; v+=1ULL<<w) {
            wide digit[16]{};
            code.split(v,digit);
            f.digit = digit[1];
            s.digit = digit[0];
            for (auto j:todo) assign(group[j],sorted(group[j]));
            if (solve(0)) { swapped = 1; return true; }
        }
        return false;
    }
    bool repair(const Delivery& d, const V<u>& todo) {
        fixed.assign(group.size(),1);
        V<u> lines;
        for (u j=0; j<group.size(); ++j) if (group[j].need) {
            stuck.push_back(j);
            fixed[j] = 0;
            u line = group[j].base/16;
            if (lines.empty() || lines.back()!=line) lines.push_back(line);
        }
        left = stuck.size();
        if (solve(0)) return true;
        struct Freedom {
            wide origin, step, count;
            u line;
            reorder::Hidden code;
        };
        V<Freedom> choices;
        wide n = 1;
        for (auto line:lines) {
            auto& s = d.s[line];
            reorder::Hidden code;
            code.unpack(s.header(),s);
            wide step = 1ULL<<(code.explicit_bits(code.prefix)-code.bits());
            wide origin = digits(code,s);
            assert(origin<step);
            wide count = std::min<wide>(32,1+(code.variants-1-origin)/step);
            n = std::min<wide>(1024,n*count);
            choices.push_back({origin,step,count,line,code});
        }
        for (trials=1; trials<n; ++trials) {
            wide p = trials;
            for (auto& c:choices) {
                wide digit[16]{};
                c.code.split(c.origin+(p%c.count)*c.step,digit);
                p /= c.count;
                for (u j=0; j<c.code.t; ++j) {
                    auto h = part[16*c.line+c.code.offset[j]];
                    if (h>=0) group[h].digit = digit[j];
                }
            }
            for (auto j:todo) assign(group[j],sorted(group[j]));
            if (solve(0)) return true;
        }
        return choices.size()==1 && exchange(choices[0].line,choices[0].code,todo);
    }
    // Within an equal-answer part, the original outgoing permutation digit
    // has to be recovered after taking the kth successor. Only ties into
    // the SAME movable target part can change the new relative ordering.
    u bind(const Delivery& d, u k) {
        table = d.s;
        id.resize(d.n);
        std::iota(id.begin(),id.end(),0u);
        target.resize(d.n);
        part.assign(d.n,-1);
        for (u i=0; i<d.m; ++i) {
            auto x = d.cursor[i];
            target[x] = d.cursor[(i+k)%d.m];
            put(x,target[x]);
        }
        for (u i:d.first) classify(d,d.cursor[i]/16);
        V<u> todo;
        for (u n=0; n<group.size(); ++n) {
            auto& g = group[n];
            for (u i=0; i<g.size; ++i) {
                int h = part[target[g.base+i]];
                if (h < 0) continue;
                for (u j=0; j<i; ++j) if (part[target[g.base+j]]==h) {
                    group[h].wait.push_back(n);
                    g.need++;
                    break;
                }
            }
            if (!g.need) todo.push_back(n);
        }
        for (u i=0; i<todo.size(); ++i) {
            auto& g = group[todo[i]];
            depth = std::max(depth,g.level);
            assign(g,sorted(g));
            for (auto h:g.wait) {
                group[h].level = std::max(group[h].level,g.level+1);
                if (!--group[h].need) todo.push_back(h);
            }
        }
        if (todo.size()!=group.size() && !repair(d,todo)) return left;
        for (u x:d.cursor) moved += (x!=id[x]);
        for (u x:d.cursor) put(id[x],id[target[x]]);
        for (auto& g:group) {
            u j = g.place%16;
            assert(reorder::Hidden::rank(table[g.base/16],j,j+g.size)==g.digit);
        }
        return 0;
    }
};
}
