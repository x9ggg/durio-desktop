// 测试 harness：显式 marker 窗口记录 kill/killpg（包括 signal 0），不改变原始信号与返回值。
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static void record_signal(const char *kind, pid_t pid, int sig) {
    const char *marker = getenv("DURIO_TEST_SIGNAL_MARKER");
    const char *log = getenv("DURIO_TEST_SIGNAL_LOG");
    if (!marker || !log || access(marker, F_OK) != 0) return;
    int fd = open(log, O_WRONLY | O_APPEND | O_CREAT, 0600);
    if (fd < 0) return;
    char line[128];
    int n = snprintf(line, sizeof(line), "%s %d %d\n", kind, (int)pid, sig);
    if (n > 0 && n < (int)sizeof(line)) (void)write(fd, line, (size_t)n);
    close(fd);
}
static int observe_kill(pid_t pid, int sig) {
    int saved = errno;
    record_signal("kill", pid, sig);
    errno = saved;
    int (*original)(pid_t, int) = dlsym(RTLD_NEXT, "kill");
    return original(pid, sig);
}
static int observe_killpg(pid_t group, int sig) {
    int saved = errno;
    record_signal("killpg", group, sig);
    errno = saved;
    int (*original)(pid_t, int) = dlsym(RTLD_NEXT, "killpg");
    return original(group, sig);
}
__attribute__((used, section("__DATA,__interpose")))
static const struct { const void *replacement; const void *original; } interposers[] = {
    {(const void *)observe_kill, (const void *)kill},
    {(const void *)observe_killpg, (const void *)killpg},
};

int durio_next_reentry_for_test(void) {
    int mask = 0;
    if (dlsym(RTLD_NEXT, "kill") == (void *)observe_kill) mask |= 1;
    if (dlsym(RTLD_NEXT, "killpg") == (void *)observe_killpg) mask |= 2;
    return mask;
}
