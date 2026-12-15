"""Build both circuits independently by Euler tours and count their good switches."""

from collections import Counter

P = (5,1,2,0,3,4)
Q = (1,0,3,2,4,5)
R = (3,2,0,4,5,1)


def euler_permutation(graph):
    """Arcs have distinct integer names. Return the cyclic successor on arc names."""
    stack = [(0,None)]
    post = []
    while stack:
        v, arc = stack[-1]
        if graph[v]:
            stack.append(graph[v].pop())
        else:
            stack.pop()
            if arc is not None:
                post.append(arc)
    assert sorted(post) == list(range(len(post))) and not any(graph)
    order = post[::-1]
    permutation = [0]*len(post)
    for a,b in zip(order,order[1:]+order[:1]):
        permutation[a] = b
    return permutation


def base_tours(k):
    t = 6**(k-1)
    n = 6*t
    red_graph = [[] for _ in range(n//2)]
    blue_graph = [[] for _ in range(n)]
    for v in range(n):
        a,u = divmod(v,t)
        w = 6*u+P[a]
        red_graph[v % (3*t)].append((w % (3*t),w))
        for layer, perm in enumerate((Q,R)):
            w = 6*u+perm[a]
            blue_graph[v].append((w,w+layer*n))
    red, blue = euler_permutation(red_graph), euler_permutation(blue_graph)
    assert len(red) == n and len(blue) == 2*n
    for v in range(n):
        a,u = divmod(v,t)
        assert red[v]//6 == u and red[v]%6 in (P[a],P[(a+3)%6])
        assert {blue[v],blue[n+v]} == {6*u+Q[a],n+6*u+R[a]}
    places = list(range(3*t,4*t,6))
    return (red,[(v-3*t,v) for v in places]),(blue,[(v,n+v) for v in places])


def switched(base, switches, mask):
    out = base.copy()
    for j,(a,b) in enumerate(switches):
        if mask >> j & 1:
            out[a],out[b] = out[b],out[a]
    return out


def orbit_labels(route):
    label = [-1]*len(route)
    number = 0
    for i in range(len(route)):
        if label[i] >= 0:
            continue
        j = i
        while label[j] < 0:
            label[j] = number
            j = route[j]
        assert j == i
        number += 1
    return label,number


def repair(base,switches,mask):
    start = mask
    while True:
        route = switched(base,switches,mask)
        label,count = orbit_labels(route)
        if count == 1:
            return mask
        for j,(a,b) in enumerate(switches):
            if (mask >> j & 1) and label[a] != label[b]:
                mask ^= 1 << j
                break
        else:
            raise AssertionError((start,mask,count))


def bareiss(matrix):
    """Exact determinant by fraction-free elimination of a Laplacian cofactor."""
    if not matrix:
        return 1
    prev = 1
    for i in range(len(matrix)-1):
        pivot = matrix[i][i]
        assert pivot > 0
        for j in range(i+1,len(matrix)):
            row = matrix[j]
            a = row[i]
            for col in range(i+1,len(matrix)):
                row[col] = (pivot*row[col]-a*matrix[i][col])//prev
        prev = pivot
    return matrix[-1][-1]


def good_count(base,switches):
    """A token in this cyclic list identifies the next switch on the base tour."""
    slot = {v:i for i,pair in enumerate(switches) for v in pair}
    visits = []
    v = 0
    for _ in base:
        if v in slot:
            visits.append(slot[v])
        v = base[v]
    assert v == 0 and len(visits) == 2*len(switches)
    m = len(switches)
    lap = [[2*int(i==j) for j in range(m)] for i in range(m)]
    for i,j in zip(visits,visits[1:]+visits[:1]):
        lap[i][j] -= 1
    return bareiss([r[:-1] for r in lap[:-1]])


def code(a):
    return bytes([1+a//3,3,3,3,1,1+a%3])


def coded_rows(red,blue,k):
    """Spell each physical rotation's prefix directly from the spliced routes."""
    n = len(red)
    t = n//6
    nxt = red+[n+b for b in blue]
    nxt[1],nxt[n+1] = nxt[n+1],nxt[1]
    word = [code((v%n)//t) for v in range(len(nxt))]
    predecessor = [0]*len(nxt)
    for a,b in enumerate(nxt):
        predecessor[b] = word[a][-1]
    rows = []
    for v,block in enumerate(word):
        p = v
        blocks = []
        for _ in range(k+2):
            blocks.append(word[p])
            p = nxt[p]
        window = b''.join(blocks)
        for r in range(6):
            # Equal length, with a full marker and the distinguishing exit.
            rows.append((window[r:r+6*(k+1)],r,block[r-1] if r else predecessor[v]))
    rows.sort()
    assert all(a[0]!=b[0] for a,b in zip(rows,rows[1:]))
    assert Counter(r for key,r,h in rows) == {r:3*n for r in range(6)}
    return rows,nxt
