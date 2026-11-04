#include <stdio.h>
#include <unistd.h>
#include <signal.h>
#include <errno.h>
#include <string.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <sys/sysctl.h>
#include <libproc.h>
#include <sys/proc_info.h>
static void show(pid_t pg, const char *when){
  pid_t pids[256]; memset(pids,0,sizeof pids);
  int n1 = proc_listpids(PROC_PGRP_ONLY, pg, pids, sizeof pids);
  int n2 = proc_listpgrppids(pg, pids, sizeof pids);
  int mib[4]={CTL_KERN,KERN_PROC,KERN_PROC_PGRP,pg}; size_t len=0; sysctl(mib,4,NULL,&len,NULL,0);
  struct kinfo_proc *kp = malloc(len?len:1); sysctl(mib,4,kp,&len,NULL,0); int nk = len/sizeof(struct kinfo_proc);
  printf("%s: listpids=%d listpgrp=%d sysctl=%d:", when, n1, n2, nk);
  for(int i=0;i<nk;i++) printf(" %d(stat=%d)", kp[i].kp_proc.p_pid, kp[i].kp_proc.p_stat);
  int k; struct proc_bsdinfo bi; k=proc_pidinfo(pg,PROC_PIDTBSDINFO,0,&bi,sizeof bi); printf(" | leader bsdinfo=%d st=%u", k, k>0?bi.pbi_status:0);
  struct proc_bsdshortinfo sb; k=proc_pidinfo(pg,PROC_PIDT_SHORTBSDINFO,0,&sb,sizeof sb); printf(" short=%d st=%u\n", k, k>0?sb.pbsi_status:0);
}
int main(){
  pid_t c = fork();
  if(c==0){ setpgid(0,0); if(fork()==0){ sleep(1); _exit(0);} _exit(3);} 
  setpgid(c,c);
  usleep(200000);
  show(c, "leader zombie, grandchild alive");
  sleep(2);
  show(c, "leader zombie, grandchild gone");
  int st; waitpid(c,&st,0);
  show(c, "after reap");
  pid_t d = fork(); if(d==0){ setpgid(0,0); sleep(5); _exit(0);} setpgid(d,d); usleep(100000);
  show(d, "alive leader");
  kill(d,9); waitpid(d,&st,0);
  return 0;
}
