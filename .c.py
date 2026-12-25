import socket, sys
made = 0
for _ in range(int(sys.argv[2])):
    try:
        c = socket.create_connection((sys.argv[1], 6379)); c.close(); made += 1
    except OSError as error:
        print("stopped:", error); break
print("connections closed:", made)
