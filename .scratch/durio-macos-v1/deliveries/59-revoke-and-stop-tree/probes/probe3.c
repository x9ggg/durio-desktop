#include <stdio.h>
#include <unistd.h>
#include <errno.h>
#include <string.h>
#include <sys/wait.h>
#include <libproc.h>
#include <sys/proc_info.h>
int main(){
  pid_t c = fork(); if(c==0) _exit(0); usleep(100000);
  struct proc_bsdinfo bi; errno=0; int k=proc_pidinfo(c,PROC_PIDTBSDINFO,0,&bi,sizeof bi);
  printf("zombie: k=%d errno=%d %s\n",k,errno,strerror(errno));
  int st; waitpid(c,&st,0);
  errno=0; k=proc_pidinfo(c,PROC_PIDTBSDINFO,0,&bi,sizeof bi); printf("reaped: k=%d errno=%d %s\n",k,errno,strerror(errno));
  errno=0; k=proc_pidinfo(1,PROC_PIDTBSDINFO,0,&bi,sizeof bi); printf("launchd: k=%d errno=%d %s st=%u start=%llu\n",k,errno,strerror(errno),bi.pbi_status,bi.pbi_start_tvsec);
  errno=0; k=proc_pidinfo(getpid(),PROC_PIDTBSDINFO,0,&bi,sizeof bi); printf("self: k=%d pgid=%u start=%llu.%llu\n",k,bi.pbi_pgid,bi.pbi_start_tvsec,bi.pbi_start_tvusec);
  pid_t pids[8]; errno=0; int n=proc_listpgrppids(1,pids,sizeof pids); printf("pgrp1 n=%d errno=%d\n",n,errno);
  return 0;
}
