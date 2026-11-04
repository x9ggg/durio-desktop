#include <stdio.h>
#include <stddef.h>
#include <libproc.h>
#include <sys/proc_info.h>
int main(){
 printf("sizeof socket_fdinfo=%zu proc_fdinfo=%zu\n", sizeof(struct socket_fdinfo), sizeof(struct proc_fdinfo));
 printf("soi_kind=%zu\n", offsetof(struct socket_fdinfo, psi.soi_kind));
 printf("soi_family=%zu\n", offsetof(struct socket_fdinfo, psi.soi_family));
 printf("tcpsi_state=%zu\n", offsetof(struct socket_fdinfo, psi.soi_proto.pri_tcp.tcpsi_state));
 printf("insi_lport=%zu\n", offsetof(struct socket_fdinfo, psi.soi_proto.pri_tcp.tcpsi_ini.insi_lport));
 printf("insi_vflag=%zu\n", offsetof(struct socket_fdinfo, psi.soi_proto.pri_tcp.tcpsi_ini.insi_vflag));
 printf("insi_laddr=%zu\n", offsetof(struct socket_fdinfo, psi.soi_proto.pri_tcp.tcpsi_ini.insi_laddr));
 printf("laddr4=%zu\n", offsetof(struct socket_fdinfo, psi.soi_proto.pri_tcp.tcpsi_ini.insi_laddr.ina_46.i46a_addr4));
 printf("SOCKINFO_TCP=%d TSI_S_LISTEN=%d PROX_FDTYPE_SOCKET=%d PROC_PIDFDSOCKETINFO=%d INI_IPV4=%d INI_IPV6=%d\n", SOCKINFO_TCP, TSI_S_LISTEN, PROX_FDTYPE_SOCKET, PROC_PIDFDSOCKETINFO, INI_IPV4, INI_IPV6);
}
