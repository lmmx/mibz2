import ast, sys
for path in sys.argv[1:]:
    total = {}
    rows = []
    for line in open(path):
        name, rest = line.strip().split(' ',1)
        parts = ast.literal_eval('[' + rest.replace('] [','],[') + ']')
        for i,arr in enumerate(parts):
            key = name + str(i)
            old = total.setdefault(key,[0]*len(arr))
            total[key] = [a+b for a,b in zip(old,arr,strict=True)]
        if name == 'S': rows.append(parts)
    print(len(rows), total)
