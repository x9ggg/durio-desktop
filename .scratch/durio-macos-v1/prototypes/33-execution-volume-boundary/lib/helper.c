/* PROTOTYPE (ticket 29) helper — throwaway. Subcommands:
 *   spawn <pidfd> [--inherit N]... -- argv...   posix_spawn argv with responsibility disclaim + new session; only fds 0-2 (+ --inherit) survive; writes child pid to fd <pidfd>; waits; exits with child's status
 *   tree <pid>                 print descendant pids (via proc_listchildpids) one per line
 *   resp <rootpid>             print every pid whose responsible pid == rootpid: "pid ppid pgid path"
 *   sockowner <lport> <rport> <pid...>  print the pid owning a TCP socket with local port lport and remote port rport
 *   pathof <pid>               print executable path
 *   statfs <path>              print "mntfromname\tmntonname\tfstypename\tfsid0,fsid1\tflags" for the file system holding <path>   (ticket 33)
 *   link <src> <dst>           call link(2) and print OK or the errno name (EXDEV, EPERM, ...)                                        (ticket 33)
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <spawn.h>
#include <signal.h>
#include <sys/wait.h>
#include <sys/proc_info.h>
#include <libproc.h>
#include <arpa/inet.h>
#include <sys/param.h>
#include <sys/mount.h>
extern pid_t responsibility_get_pid_responsible_for_pid(pid_t);
extern int responsibility_spawnattrs_setdisclaim(posix_spawnattr_t *attrs, int disclaim);
extern char **environ;

static int cmd_spawn(int argc, char **argv) {
  int pidfd = atoi(argv[1]);
  posix_spawnattr_t attr; posix_spawnattr_init(&attr);
  posix_spawnattr_setflags(&attr, POSIX_SPAWN_SETSID | POSIX_SPAWN_CLOEXEC_DEFAULT);
  if (responsibility_spawnattrs_setdisclaim(&attr, 1) != 0) { perror("setdisclaim"); return 3; }
  /* keep stdio 0,1,2 only (CLOEXEC_DEFAULT closes everything else, including pidfd), plus any --inherit N */
  posix_spawn_file_actions_t fa; posix_spawn_file_actions_init(&fa);
  posix_spawn_file_actions_addinherit_np(&fa, 0); posix_spawn_file_actions_addinherit_np(&fa, 1); posix_spawn_file_actions_addinherit_np(&fa, 2);
  int i = 2;
  while (i < argc && strcmp(argv[i], "--inherit") == 0 && i + 1 < argc) { posix_spawn_file_actions_addinherit_np(&fa, atoi(argv[i + 1])); i += 2; }
  if (i >= argc || strcmp(argv[i], "--") != 0 || i + 1 >= argc) { fprintf(stderr, "usage: spawn <pidfd> [--inherit N]... -- argv...\n"); return 2; }
  pid_t child;
  int rc = posix_spawn(&child, argv[i + 1], &fa, &attr, &argv[i + 1], environ);
  if (rc != 0) { fprintf(stderr, "posix_spawn: %s\n", strerror(rc)); return 127; }
  char buf[32]; int n = snprintf(buf, sizeof buf, "%d\n", child); write(pidfd, buf, n); close(pidfd);
  int st = 0;
  while (waitpid(child, &st, 0) < 0 && errno == EINTR) {}
  if (WIFSIGNALED(st)) { fprintf(stderr, "child killed by signal %d\n", WTERMSIG(st)); return 128 + WTERMSIG(st); }
  return WEXITSTATUS(st);
}

static void print_tree(pid_t pid) {
  int bytes = proc_listchildpids(pid, NULL, 0);
  if (bytes <= 0) return;
  pid_t *buf = malloc(bytes);
  int n = proc_listchildpids(pid, buf, bytes);
  for (int i = 0; i < n; i++) { printf("%d\n", buf[i]); print_tree(buf[i]); }
  free(buf);
}

static int cmd_resp(int argc, char **argv) {
  pid_t root = atoi(argv[1]);
  int bytes = proc_listpids(PROC_ALL_PIDS, 0, NULL, 0);
  pid_t *buf = malloc(bytes);
  int n = proc_listpids(PROC_ALL_PIDS, 0, buf, bytes) / sizeof(pid_t);
  for (int i = 0; i < n; i++) {
    if (buf[i] <= 0) continue;
    if (responsibility_get_pid_responsible_for_pid(buf[i]) != root) continue;
    struct proc_bsdinfo bi; char path[PROC_PIDPATHINFO_MAXSIZE] = "?";
    int ok = proc_pidinfo(buf[i], PROC_PIDTBSDINFO, 0, &bi, sizeof bi) == sizeof bi;
    proc_pidpath(buf[i], path, sizeof path);
    printf("%d %d %d %s\n", buf[i], ok ? bi.pbi_ppid : -1, ok ? bi.pbi_pgid : -1, path);
  }
  return 0;
}

static int cmd_sockowner(int argc, char **argv) {
  int lport = atoi(argv[1]), rport = atoi(argv[2]);
  for (int a = 3; a < argc; a++) {
    pid_t pid = atoi(argv[a]);
    int bytes = proc_pidinfo(pid, PROC_PIDLISTFDS, 0, NULL, 0);
    if (bytes <= 0) continue;
    struct proc_fdinfo *fds = malloc(bytes);
    int n = proc_pidinfo(pid, PROC_PIDLISTFDS, 0, fds, bytes) / PROC_PIDLISTFD_SIZE;
    for (int i = 0; i < n; i++) {
      if (fds[i].proc_fdtype != PROX_FDTYPE_SOCKET) continue;
      struct socket_fdinfo si;
      if (proc_pidfdinfo(pid, fds[i].proc_fd, PROC_PIDFDSOCKETINFO, &si, sizeof si) != sizeof si) continue;
      if (si.psi.soi_kind != SOCKINFO_TCP) continue;
      int lp = ntohs(si.psi.soi_proto.pri_tcp.tcpsi_ini.insi_lport);
      int rp = ntohs(si.psi.soi_proto.pri_tcp.tcpsi_ini.insi_fport);
      if (lp == lport && rp == rport) { printf("%d\n", pid); free(fds); return 0; }
    }
    free(fds);
  }
  return 1;
}

static int cmd_statfs(int argc, char **argv) {
  struct statfs s;
  if (statfs(argv[1], &s) != 0) { perror("statfs"); return 1; }
  printf("%s\t%s\t%s\t%d,%d\t%u\n", s.f_mntfromname, s.f_mntonname, s.f_fstypename, s.f_fsid.val[0], s.f_fsid.val[1], s.f_flags);
  return 0;
}

static int cmd_link(int argc, char **argv) {
  if (link(argv[1], argv[2]) == 0) { puts("OK"); return 0; }
  const char *name = errno == EXDEV ? "EXDEV" : errno == EPERM ? "EPERM" : errno == EACCES ? "EACCES" : errno == EEXIST ? "EEXIST" : errno == ENOENT ? "ENOENT" : errno == EMLINK ? "EMLINK" : strerror(errno);
  printf("%s\n", name);
  return 1;
}

int main(int argc, char **argv) {
  if (argc < 2) { fprintf(stderr, "usage: helper spawn|tree|resp|sockowner|pathof|statfs|link ...\n"); return 2; }
  if (!strcmp(argv[1], "spawn")) return cmd_spawn(argc - 1, argv + 1);
  if (!strcmp(argv[1], "tree")) { print_tree(atoi(argv[2])); return 0; }
  if (!strcmp(argv[1], "resp")) return cmd_resp(argc - 1, argv + 1);
  if (!strcmp(argv[1], "sockowner")) return cmd_sockowner(argc - 1, argv + 1);
  if (!strcmp(argv[1], "statfs") && argc == 3) return cmd_statfs(argc - 1, argv + 1);
  if (!strcmp(argv[1], "link") && argc == 4) return cmd_link(argc - 1, argv + 1);
  if (!strcmp(argv[1], "pathof")) { char p[PROC_PIDPATHINFO_MAXSIZE]; if (proc_pidpath(atoi(argv[2]), p, sizeof p) <= 0) return 1; printf("%s\n", p); return 0; }
  return 2;
}
