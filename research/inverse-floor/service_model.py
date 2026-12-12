def jobs(rows,tag):
    work=[a['work'] for a in rows]*4
    loads=[0]*10
    end=[]
    for i,w in enumerate(work):
        j=loads.index(min(loads));loads[j]+=w
        end.append(loads[j])
    latest=0;starts=sorted((t-w) for t,w in zip(end,work))
    from bisect import bisect_left
    over=0
    for i,t in enumerate(end):
        latest=max(latest,t)
        over=max(over,bisect_left(starts,latest)-i)
    cap=83880*4905
    print(tag,'FIFO dispatch peak',max(loads),max(loads)/4905000,'ticks left',cap-max(loads),'live until instant ordered take',over)
    loads=[0]*10
    by=[0]*len(work)
    for i in sorted(range(len(work)),key=lambda j:-work[j]):
        j=loads.index(min(loads));loads[j]+=work[i];by[i]=j
    print(tag,'LPT peak',max(loads),max(loads)/4905000,'ticks left',cap-max(loads))
    # Greedy within successive windows. Assign work
    # in decreasing order to the least loaded worker.
    for width in [10,20,40,80,160,320,640,1724]:
        load=[0]*10
        ordered=[0]*len(work)
        for i in range(0,len(work),width):
            for j in sorted(range(i,min(i+width,len(work))),key=lambda k:-work[k]):
                k=load.index(min(load));load[k]+=work[j];ordered[j]=k
        print(tag,'span',width,'peak',max(load),round(max(load)/4905000,6),'ticks left',cap-max(load))
