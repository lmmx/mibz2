#pragma once
#include "optimize.hpp"
namespace tworeg {
// Prescribed issue times with a forced turn at the first request. Among
// the feasible rotations choose largest possible authority rank for the
// native answer used at each visit. This minimizes *all* prefix covers.
inline B lax(const A&q,const Constraints &c){
    U n=q.size();
    assert(c.ok && (n==1||c.forced[0]));
    U cap=0;
    B s(n);
    for(U i=0;i<n;i++){
        if(c.forced[i]||(c.allowed[i]&&q[i]>cap)){
            s[i]=1;
            cap=q[i];
        }
    }
    return s;
}
inline A triggers(const A&q,const B&s){
    A r(q.size());
    U a=0;
    for(U i=0;i<q.size();i++){
        r[i]=i?min(q[i],a):1;
        if(s[i])a=q[i];
    }
    return r;
}
} // namespace tworeg
