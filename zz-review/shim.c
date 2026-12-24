// Counts the calls that change files under SHIM_DIR, in order over all
// threads, and at one of them kills the process, fails, cancels or runs a hook.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <spawn.h>
#include <stdarg.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <unistd.h>
#include <sys/statvfs.h>
static atomic_int counter;
static const char *dir_, *mode_, *hook_, *cancel_, *log_, *ops_;
static int at_, err_, from_;
extern char **environ;
__attribute__((constructor)) static void init(void) {
  dir_ = getenv("SHIM_DIR"); mode_ = getenv("SHIM_MODE"); hook_ = getenv("SHIM_HOOK");
  cancel_ = getenv("CANCEL_FILE"); log_ = getenv("SHIM_LOG"); ops_ = getenv("SHIM_OPS");
  at_ = getenv("SHIM_AT") ? atoi(getenv("SHIM_AT")) : 0;
  err_ = getenv("SHIM_ERR") ? atoi(getenv("SHIM_ERR")) : 0;
  from_ = getenv("SHIM_FROM") != NULL;
}
static int rawopen(const char *p, int f) { return syscall(SYS_openat, AT_FDCWD, p, f, 0600); }
// Returns nonzero when the call must fail with errno set.
static int step(const char *op, const char *path) {
  if (!dir_ || !path || strncmp(path, dir_, strlen(dir_))) return 0;
  int n = atomic_fetch_add(&counter, 1) + 1;
  if (log_) {
    char line[1500]; int len = snprintf(line, sizeof line, "%d %s %s\n", n, op, path + strlen(dir_));
    int fd = rawopen(log_, O_WRONLY | O_CREAT | O_APPEND);
    syscall(SYS_write, fd, line, len); syscall(SYS_close, fd);
  }
  if (!mode_ || !at_) return 0;
  if (!strcmp(mode_, "kill") && n == at_) { syscall(SYS_kill, getpid(), SIGKILL); for (;;) pause(); }
  if (!strcmp(mode_, "fail") && (n == at_ || (from_ && n > at_))) {
    if (ops_ && !strstr(ops_, op)) return 0;
    errno = err_; return 1;
  }
  if (!strcmp(mode_, "cancel") && n == at_) {
    syscall(SYS_close, rawopen(cancel_, O_WRONLY | O_CREAT)); usleep(30000);
  }
  if (!strcmp(mode_, "hook") && n == at_) {
    char *argv[] = {"/bin/sh", "-c", (char *)hook_, NULL}; pid_t pid; int st;
    char *env[64]; int k = 0;
    for (char **e = environ; *e && k < 63; e++)
      if (strncmp(*e, "LD_PRELOAD", 10) && strncmp(*e, "SHIM_", 5)) env[k++] = *e;
    env[k] = NULL;
    if (!posix_spawn(&pid, "/bin/sh", NULL, NULL, argv, env)) waitpid(pid, &st, 0);
  }
  return 0;
}
static const char *fdpath(int fd, char *buf, size_t n) {
  char p[64]; snprintf(p, sizeof p, "/proc/self/fd/%d", fd);
  ssize_t l = readlink(p, buf, n - 1); if (l < 0) return NULL; buf[l] = 0; return buf;
}
#define REAL(ret, name, ...) static ret (*real)(__VA_ARGS__); if (!real) real = dlsym(RTLD_NEXT, name)
#define FD(op, fd) char b_[4096]; if (step(op, fdpath(fd, b_, sizeof b_))) return -1
#define OPEN(name) int name(const char *p, int f, ...) { mode_t m = 0; if (f & (O_CREAT | O_TMPFILE)) { va_list a; va_start(a, f); m = va_arg(a, int); va_end(a); } \
  REAL(int, #name, const char *, int, ...); if ((f & (O_CREAT | O_TRUNC)) && step("open", p)) return -1; return real(p, f, m); }
OPEN(open) OPEN(open64)
#define OPENAT(name) int name(int d, const char *p, int f, ...) { mode_t m = 0; if (f & (O_CREAT | O_TMPFILE)) { va_list a; va_start(a, f); m = va_arg(a, int); va_end(a); } \
  REAL(int, #name, int, const char *, int, ...); if ((f & (O_CREAT | O_TRUNC)) && step("open", p)) return -1; return real(d, p, f, m); }
OPENAT(openat) OPENAT(openat64)
int rename(const char *a, const char *b) { REAL(int, "rename", const char *, const char *); if (step("rename", b)) return -1; return real(a, b); }
int link(const char *a, const char *b) { REAL(int, "link", const char *, const char *); if (step("link", b)) return -1; return real(a, b); }
int linkat(int c, const char *a, int d, const char *b, int f) { REAL(int, "linkat", int, const char *, int, const char *, int); if (step("link", b)) return -1; return real(c, a, d, b, f); }
int mkdir(const char *a, mode_t m) { REAL(int, "mkdir", const char *, mode_t); if (step("mkdir", a)) return -1; return real(a, m); }
int rmdir(const char *a) { REAL(int, "rmdir", const char *); if (step("rmdir", a)) return -1; return real(a); }
int unlink(const char *a) { REAL(int, "unlink", const char *); if (step("unlink", a)) return -1; return real(a); }
int chmod(const char *a, mode_t m) { REAL(int, "chmod", const char *, mode_t); if (step("chmod", a)) return -1; return real(a, m); }
int fchmod(int fd, mode_t m) { REAL(int, "fchmod", int, mode_t); FD("chmod", fd); return real(fd, m); }
ssize_t write(int fd, const void *p, size_t n) { REAL(ssize_t, "write", int, const void *, size_t); FD("write", fd); return real(fd, p, n); }
ssize_t pwrite(int fd, const void *p, size_t n, off_t o) { REAL(ssize_t, "pwrite", int, const void *, size_t, off_t); FD("write", fd); return real(fd, p, n, o); }
ssize_t pwrite64(int fd, const void *p, size_t n, off64_t o) { REAL(ssize_t, "pwrite64", int, const void *, size_t, off64_t); FD("write", fd); return real(fd, p, n, o); }
ssize_t copy_file_range(int i, off64_t *io, int o, off64_t *oo, size_t n, unsigned f) { REAL(ssize_t, "copy_file_range", int, off64_t *, int, off64_t *, size_t, unsigned); FD("write", o); return real(i, io, o, oo, n, f); }
ssize_t sendfile64(int o, int i, off64_t *off, size_t n) { REAL(ssize_t, "sendfile64", int, int, off64_t *, size_t); FD("write", o); return real(o, i, off, n); }
int ftruncate(int fd, off_t l) { REAL(int, "ftruncate", int, off_t); FD("truncate", fd); return real(fd, l); }
int ftruncate64(int fd, off64_t l) { REAL(int, "ftruncate64", int, off64_t); FD("truncate", fd); return real(fd, l); }
int fsync(int fd) { REAL(int, "fsync", int); FD("fsync", fd); return real(fd); }
int fdatasync(int fd) { REAL(int, "fdatasync", int); FD("fsync", fd); return real(fd); }
int statvfs64(const char *p, struct statvfs64 *b) { REAL(int, "statvfs64", const char *, struct statvfs64 *); int r = real(p, b); if (!r && getenv("SHIM_BIGDISK")) b->f_bavail = b->f_blocks = 1 << 28; return r; }
int statvfs(const char *p, struct statvfs *b) { REAL(int, "statvfs", const char *, struct statvfs *); int r = real(p, b); if (!r && getenv("SHIM_BIGDISK")) b->f_bavail = b->f_blocks = 1 << 28; return r; }
