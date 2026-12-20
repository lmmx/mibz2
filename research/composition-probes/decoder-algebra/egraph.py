"""Unary stage e-graph. Classes denote equivalent prefix computations.

An enode is (operator, input e-class). Hash-consing a canonical child is
congruence closure. Only local equalities backed by the Lean export may
merge classes. Keep the graph acyclic and enumerate every representative
because the second-pass cache/overlap score is not a tree cost.
"""
from itertools import product


class Graph:
    def __init__(self):
        self.parents = []
        self.nodes = {}

    def find(self, i):
        while self.parents[i] != i:
            self.parents[i] = self.parents[self.parents[i]]
            i = self.parents[i]
        return i

    def merge(self, a, b):
        a, b = self.find(a), self.find(b)
        if a == b:
            return False
        self.parents[max(a, b)] = min(a, b)
        return True

    def chain(self, ops, child=None, create=True):
        for op in ops:
            key = (op, None if child is None else self.find(child))
            if key not in self.nodes:
                if not create:
                    return None
                self.nodes[key] = len(self.parents)
                self.parents.append(len(self.parents))
            child = self.find(self.nodes[key])
        return child

    def rebuild(self):
        while True:
            changed = False
            updated = {}
            for (op, child), i in self.nodes.items():
                key = (op, None if child is None else self.find(child))
                changed |= self.merge(updated.setdefault(key, self.find(i)), i)
            self.nodes = updated
            if not changed:
                break

    def saturate(self, rules):
        while True:
            changed = False
            roots = sorted({self.find(i) for i in self.parents})
            for (left, right), child in product(rules, roots):
                source = self.chain(left, child, create=False)
                if source is not None:
                    changed |= self.merge(source, self.chain(right, child))
            self.rebuild()
            if not changed:
                break

    def extract(self, root, seen=()):
        root = self.find(root)
        if root in seen:
            raise ValueError("cyclic extraction requires an explicit bound")
        for (op, child), i in self.nodes.items():
            if self.find(i) != root:
                continue
            if child is None:
                yield (op,)
            else:
                for prefix in self.extract(child, (*seen, root)):
                    yield (*prefix, op)


def difference(a, b):
    """Strip unchanged source and consumer context from a certified pair."""
    while a and b and a[0] == b[0]:
        a, b = a[1:], b[1:]
    while a and b and a[-1] == b[-1]:
        a, b = a[:-1], b[:-1]
    if not a or not b:
        raise ValueError("empty side would create an unbounded insertion rule")
    return a, b


def discover(ground, seed):
    # Verify the available ground proofs cover every local rewrite in
    # every accepted context. Reject missing certificates before pricing.
    rules = set()
    certified = set()
    for a, edges in ground.rules.items():
        for _, b in edges:
            lhs, rhs = ground.shapes[a], ground.shapes[b]
            rules.add(difference(lhs, rhs))
            certified.add((lhs, rhs))
    graph = Graph()
    root = graph.chain(ground.shapes[seed])
    graph.saturate(sorted(rules))
    terms = set(graph.extract(root))
    names = {shape: name for name, shape in ground.shapes.items()}
    if len(names) != len(ground.shapes) or not terms <= names.keys():
        raise ValueError("uncertified or ambiguous term")
    for term, (lhs, rhs) in product(terms, rules):
        for i in range(len(term) - len(lhs) + 1):
            if term[i:i+len(lhs)] == lhs:
                dst = term[:i] + rhs + term[i+len(lhs):]
                if dst not in terms or (term, dst) not in certified:
                    raise ValueError(("missing proof in context", term, dst))
    return {names[t] for t in terms}, {
        "classes": len({graph.find(i) for i in graph.parents}),
        "enodes": len(graph.nodes), "terms": len(terms),
        "local_equations": len(rules) // 2, "ground_equations": len(certified) // 2,
    }
