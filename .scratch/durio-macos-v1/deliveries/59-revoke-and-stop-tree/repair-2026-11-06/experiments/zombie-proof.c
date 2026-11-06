#include <errno.h>
#include <libproc.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <sys/proc.h>
#include <sys/wait.h>
#include <unistd.h>

int main(void) {
    pid_t child = fork();
    if (child < 0) return 1;
    if (child == 0) {
        if (setpgid(0, 0) != 0) _exit(2);
        _exit(0);
    }
    siginfo_t exit_info = {0};
    if (waitid(P_PID, child, &exit_info, WEXITED | WNOWAIT) != 0) return 3;
    int ok = exit_info.si_status == 0;
    printf("owned child=%d exited=%d status=%d, not reaped\n", child, exit_info.si_pid == child, exit_info.si_status);
    struct proc_bsdinfo previous = {0};
    for (int snapshot = 0; snapshot < 2; snapshot++) {
        pid_t pids[8] = {0};
        int bytes = proc_listpids(PROC_PGRP_ONLY, child, pids, sizeof(pids));
        printf("snapshot %d: members bytes=%d pid=%d\n", snapshot, bytes, pids[0]);
        ok &= bytes == sizeof(pid_t) && pids[0] == child;
        struct proc_bsdinfo regular = {0};
        errno = 0;
        int regular_bytes = proc_pidinfo(child, PROC_PIDTBSDINFO, 0, &regular, sizeof(regular));
        printf("arg=0 bytes=%d errno=%d (%s)\n", regular_bytes, errno, strerror(errno));
        struct proc_bsdinfo zombie = {0};
        errno = 0;
        int zombie_bytes = proc_pidinfo(child, PROC_PIDTBSDINFO, 1, &zombie, sizeof(zombie));
        printf("arg=1 bytes=%d errno=%d pid=%u group=%u status=%u start=%llu.%06llu\n", zombie_bytes, errno, zombie.pbi_pid, zombie.pbi_pgid, zombie.pbi_status, zombie.pbi_start_tvsec, zombie.pbi_start_tvusec);
        ok &= zombie_bytes == sizeof(zombie) && zombie.pbi_pid == (uint32_t)child && zombie.pbi_pgid == (uint32_t)child && zombie.pbi_status == SZOMB;
        if (snapshot) ok &= previous.pbi_start_tvsec == zombie.pbi_start_tvsec && previous.pbi_start_tvusec == zombie.pbi_start_tvusec;
        previous = zombie;
        errno = 0;
        int probe = killpg(child, 0);
        printf("killpg(0): rc=%d errno=%d (%s)\n", probe, errno, strerror(errno));
    }
    int status = 0;
    ok &= waitpid(child, &status, 0) == child;
    printf("reaped owned child=%d result=%s\n", child, ok ? "PASS" : "FAIL");
    return ok ? 0 : 4;
}
