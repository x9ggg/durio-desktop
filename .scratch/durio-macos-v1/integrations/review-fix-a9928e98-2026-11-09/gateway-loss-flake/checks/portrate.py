import socket, time, sys
prev=None; out=open(sys.argv[1],'w')
for i in range(int(sys.argv[2])):
    s=socket.socket(); s.bind(('127.0.0.1',0)); p=s.getsockname()[1]; s.close()
    if prev is not None:
        d=(p-prev)%16384
        out.write(f"{time.strftime('%H:%M:%S')} {p} {d}\n"); out.flush()
    prev=p; time.sleep(0.5)
