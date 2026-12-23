# Many Studio-like statements at once: server limit and client close at the same deadline.
import pymysql, struct, time, threading, sys, random
port=int(sys.argv[1]); rounds=int(sys.argv[2]); n=int(sys.argv[3]); secs=float(sys.argv[4]); prepared=sys.argv[5]=='p'
C=lambda: pymysql.connect(host='127.0.0.1',port=port,user='root',password='root',autocommit=True)
adm=C(); ac=adm.cursor(); ac.execute('SET GLOBAL max_connections=600'); ac.execute('SELECT VERSION()'); print(ac.fetchone(), sys.argv[2:], flush=True)
ac.execute('CREATE DATABASE IF NOT EXISTS t'); ac.execute('DROP TABLE IF EXISTS t.items'); ac.execute('CREATE TABLE t.items (id INTEGER PRIMARY KEY, label TEXT NOT NULL)'); ac.executemany('INSERT INTO t.items VALUES (%s,%s)',[(i,'x') for i in range(205)])
J=sys.argv[6]=='join'
Q='SELECT SUM(a.id+b.id+c.id+d.id+e.id+f.id) AS rullst_slept FROM t.items a,t.items b,t.items c,t.items d,t.items e,t.items f' if J else 'SELECT SLEEP(30) AS rullst_slept'
hist={}
def one(off):
    c=C(); cu=c.cursor(); dl=time.monotonic()+secs
    cu.execute('START TRANSACTION READ ONLY'); cu.execute('SET SESSION sql_select_limit = 201')
    left=max(1,int((dl-time.monotonic())*1000)+1); cu.execute(f'SET SESSION max_execution_time = {left}')
    q=Q
    if prepared:
        c._execute_command(0x16,q); p=c._read_packet(); sid=struct.unpack('<I',p._data[1:5])[0]
        nc=struct.unpack('<H',p._data[5:7])[0]
        for _ in range(nc+(0 if c.client_flag & (1<<24) else 1) if nc else 0): c._read_packet()
        c._execute_command(0x17,struct.pack('<IBI',sid,0,1))
    else: c._execute_command(3,q)
    time.sleep(max(0,dl+off-time.monotonic())); c._force_close()
bad=0
for r in range(rounds):
    ts=[threading.Thread(target=one,args=(random.uniform(-.004,.004),)) for _ in range(n)]
    [t.start() for t in ts]; [t.join() for t in ts]; t0=time.monotonic()
    marks={}; seen={}
    while True:
        ac.execute("SELECT id,command,time,state,info FROM information_schema.processlist WHERE id<>CONNECTION_ID() AND info LIKE '%rullst_slept%'"); rows=ac.fetchall(); e=time.monotonic()-t0
        for m in (0.2,1,3,6,9):
            if e>=m and m not in marks: marks[m]=len(rows)
        for x in rows: seen[x[0]]=(round(e,1),x)
        if not rows or e>40: break
        time.sleep(.1)
    bad+=len(rows); print('round',r,'left after s:',marks,'cleared' if not rows else 'LEFT', [v for v in seen.values() if v[0]>=.3][:4],flush=True)
ac.execute("SHOW GLOBAL STATUS LIKE 'Max_execution_time%'"); print(ac.fetchall()); print('STUCK',bad,'of',rounds*n)
