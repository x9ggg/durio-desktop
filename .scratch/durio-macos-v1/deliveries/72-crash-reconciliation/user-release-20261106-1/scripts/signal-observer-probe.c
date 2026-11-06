// Standalone C probe: no Host/Gateway, fork, nonzero kill, or inherited group target.
#include <dlfcn.h>
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static void expired(int signal_number) {
    (void)signal_number;
    _exit(124);
}

int main(int argc, char **argv) {
    signal(SIGALRM, expired);
    alarm(3);
    if (argc != 2) return 2;
    pid_t own = getpid();
    if (own <= 0) return 3;
    if (strcmp(argv[1], "lookup") == 0) {
        int (*diagnose)(void) = dlsym(RTLD_DEFAULT, "durio_next_reentry_for_test");
        if (!diagnose) return 4;
        int mask = diagnose();
        alarm(0);
        printf("{\"pid\":%d,\"nextReplacementMask\":%d}\n", (int)own, mask);
        return 0;
    }
    if (strcmp(argv[1], "zero") != 0) return 5;
    if (getpgrp() != own && setpgid(own, own) != 0) return 6;
    pid_t group = getpgrp();
    if (group != own) return 7;
    errno = 0;
    int individual = kill(own, 0);
    int individual_errno = errno;
    errno = 0;
    int grouped = killpg(group, 0);
    int grouped_errno = errno;
    alarm(0);
    printf("{\"pid\":%d,\"pgid\":%d,\"killReturn\":%d,\"killErrno\":%d,\"killpgReturn\":%d,\"killpgErrno\":%d}\n",
           (int)own, (int)group, individual, individual_errno, grouped, grouped_errno);
    return individual == 0 && grouped == 0 ? 0 : 8;
}
