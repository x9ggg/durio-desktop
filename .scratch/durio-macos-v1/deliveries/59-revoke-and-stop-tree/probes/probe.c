#include <stdio.h>
#include <unistd.h>
#include <signal.h>
#include <errno.h>
#include <string.h>
#include <sys/wait.h>
#include <libproc.h>
#include <sys/proc_info.h>
static void show(pid_t pg, const char *when){
  pid_t pids[64]; int n = proc_listpgrppids(pg, pids, sizeof pids);
  int r = killpg(pg, 0); int e = errno;
  printf("%s: killpg0=%d errno=%s members=%d:", when, r, r? strerror(e):"-", n/(int)sizeof(pid_t));
  for(int i=0;i<n/(int)sizeof(pid_t);i++){ struct proc_bsdinfo bi; int k=proc_pidinfo(pids[i],PROC_PIDTBSDINFO,0,&bi,sizeof bi);
    printf(" %d(%s st=%u start=%llu)", pids[i], k>0?"ok":strerror(errno), k>0?bi.pbi_status:0, k>0?bi.pbi_start_tvsec:0ULL);} 
  printf("\n");
}
int main(){
  pid_t c = fork();
  if(c==0){ setpgid(0,0); if(fork()==0){ sleep(1); _exit(0);} _exit(3);} 
  setpgid(c,c);
  usleep(200000);
  siginfo_t si; memset(&si,0,sizeof si);
  int w = waitid(P_PID, c, &si, WEXITED|WNOWAIT|WNOHANG);
  printf("waitid nowait=%d pid=%d status=%d\n", w, si.si_pid, si.si_status);
  show(c, "leader zombie, grandchild alive");
  sleep(2);
  show(c, "leader zombie, grandchild gone");
  int st; waitpid(c,&st,0);
  show(c, "after reap");
  return 0;
}
