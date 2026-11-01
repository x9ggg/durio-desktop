/* PROTOTYPE (ticket 33): flock probe. hold <file> <seconds> | try <file>  → prints HELD / LOCKED / EWOULDBLOCK */
#include <stdio.h>
#include <stdlib.h>
#include <fcntl.h>
#include <unistd.h>
#include <errno.h>
#include <string.h>
#include <sys/file.h>
int main(int argc, char **argv) {
  if (argc < 3) return 2;
  int fd = open(argv[2], O_RDWR | O_CREAT, 0644);
  if (fd < 0) { printf("OPEN_FAIL %s\n", strerror(errno)); return 1; }
  if (flock(fd, LOCK_EX | LOCK_NB) != 0) { printf("%s\n", errno == EWOULDBLOCK ? "EWOULDBLOCK" : strerror(errno)); return 1; }
  if (!strcmp(argv[1], "hold")) { printf("HELD\n"); fflush(stdout); sleep(atoi(argv[3])); }
  else printf("LOCKED\n");
  return 0;
}
