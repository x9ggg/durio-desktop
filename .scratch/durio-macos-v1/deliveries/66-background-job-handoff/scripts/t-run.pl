#!/usr/bin/perl
# mutator 的测试命令外包：在自己的进程组里运行其余参数，600 s 未结束时结束整个进程组并以 124 退出。
# 每次运行的起止时刻、退出码与此刻被变异的行（与 HEAD 的差异）追加到 $ENV{T66_LOG}。
use strict;
use POSIX qw(strftime);
my $start = strftime('%F %T', localtime);
my $pid = fork // die "fork: $!";
if ($pid == 0) { setpgrp(0, 0); exec @ARGV or die "exec: $!"; }
my $rc;
eval {
    local $SIG{ALRM} = sub { die "timeout\n" };
    alarm 600;
    waitpid($pid, 0);
    alarm 0;
    $rc = $? & 127 ? 128 + ($? & 127) : $? >> 8;
};
if ($@ eq "timeout\n") { kill 'TERM', -$pid; sleep 3; kill 'KILL', -$pid; waitpid($pid, 0); $rc = 124; }
my $diff = `git diff -U0 HEAD -- apps/desktop/src-tauri/src 2>/dev/null | grep '^[-+][^-+]' | tr '\\n' ' '`;
open(my $log, '>>', $ENV{T66_LOG}) or die;
printf $log "%s → %s rc=%d %s\n", $start, strftime('%F %T', localtime), $rc, $diff || 'baseline';
exit $rc;
