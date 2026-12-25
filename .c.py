import socket, struct, sys, threading
n = int(sys.argv[1])
server = socket.socket(); server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); server.bind(("127.0.0.1", 20000)); server.listen(1024)
def serve():
    while True:
        peer, _ = server.accept()
        threading.Thread(target=lambda p=peer: (p.recv(1), p.close()), daemon=True).start()
threading.Thread(target=serve, daemon=True).start()
made = 0
for _ in range(n):
    try:
        c = socket.create_connection(("127.0.0.1", 20000)); c.close(); made += 1
    except OSError as error:
        print("stopped:", error); break
print("connections closed:", made)
