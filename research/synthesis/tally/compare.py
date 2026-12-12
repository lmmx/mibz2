import csv
for file in ('../diagonal/queue.csv', 'queue.csv'):
    t=list(csv.DictReader(open(file)))
    assert len(t)==431
    print(file)
    for key in list(t[0])[1:]:
        print(key, sum(int(x[key]) for x in t))
    print('probes',sum(sum(int(x[key]) for key in ('byL','byF','byQ','physical','ordered','queue') if key in x) for x in t))
