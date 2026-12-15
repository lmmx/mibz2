#pragma once
// Conditional service schedule, with actual answers on the critical reads.
// Uses III's pinned, trusted scratch files. This is not a bzip2 input path.
#include "rebind.hpp"
#include <iomanip>
using namespace lead;

struct Clock {
    V<u> issue, retire, free;
    u finish = 0, pending = 0;
    Clock(const Delivery& d, const Demand& a, u k): issue(d.m), retire(d.m), free(d.m) {
        for (u i=0; i<d.m; ++i) {
            u next = i ? issue[i-1]+1 : 0;
            issue[i] = i<k ? next : std::max(next,issue[i-k]+d.ticks[i-k]);
            retire[i] = std::max(issue[i]+d.ticks[i],i ? retire[i-1]+1 : 0);
        }
        // Results may come back out of order. Only the ordered retirement
        // releases output stores. Pay pending stores first at every tick.
        u cursor=0, prev=0, left=0, slots=0;
        auto until = [&](u now) {
            assert(now>=prev);
            u paid = std::min(left,now-prev);
            left -= paid;
            slots += now-prev-paid;
            prev = now;
        };
        auto release = [&]() {
            until(retire[cursor]);
            left += a.bytes[cursor+1]-a.bytes[cursor];
            pending = std::max(pending,left);
            ++cursor;
        };
        for (u i=0; i<d.m; ++i) {
            while (cursor<d.m && retire[cursor]<=issue[i]) release();
            until(issue[i]);
            free[i] = slots;
            if (k==1) assert(free[i]==a.ready[i]);
        }
        while (cursor<d.m) release();
        finish = prev+left;
        assert(finish==slots+a.bytes.back());
    }
};

struct Bill {
    u lead=0, at=0;
    void due(u count,u free,u i) {
        if (count>free+lead) { lead=count-free; at=i; }
    }
};
struct Cover {
    Bill supply, eager, lazy;
    u lines=0, all=0, few=0, distinct=0, through=0;
    u ahead=0, where=0, early=0, early0=0;
    Cover(const Delivery& d, const Clock& t, u k) {
        Bytes seen(d.s.size(),0), sparse(seen), slot(d.n,0), occupied(d.n,0);
        for (u x:d.cursor) assert(!occupied[x]++);
        for (u i=0; i<d.m; ++i) {
            u line=d.cursor[i]/16;
            // The prefix, plus at most k-1 more native sources. This
            // includes the links for constructing the k starts from primary.
            while (through<std::min(d.m,i+k)) {
                u src=d.cursor[through++]/16;
                if (!sparse[src]) { sparse[src]=1; ++few; }
            }
            if (d.fresh[i]) {
                ++lines;
                // Every occupied slot on this line gets an answer. The
                // constituent native edges must be known for all of them.
                for (u j=16*line; j<std::min(d.n,16*line+16); ++j) {
                    if (!occupied[j]) continue;
                    u x=j;
                    for (u p=0; p<k; ++p) {
                        if (!slot[x]) { slot[x]=1; ++distinct; }
                        if (!seen[x/16]) { seen[x/16]=1; ++all; }
                        x=Link::get(d.s,x);
                    }
                }
                if (lines==std::min(d.active,512u)) { early=all; early0=few; }
            }
            assert(all>=few && few>=lines && few-lines<k);
            if (all-few>ahead) { ahead=all-few; where=i; }
            u a=t.free[i];
            supply.due(2*lines,a,i);
            eager.due(2*(lines+all),a,i);
            lazy.due(2*(lines+few),a,i);
        }
        assert(distinct==d.m && lines==d.active && all==lines && few==lines);
        if (k==1) assert(!ahead && eager.lead==lazy.lead && supply.lead==2);
    }
};
