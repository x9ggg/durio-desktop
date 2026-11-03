// 只读探针：目录对象与所在卷的身份事实。用法：volprobe <dir>...
#include <stdio.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <errno.h>
#include <sys/stat.h>
#include <sys/mount.h>
#include <sys/attr.h>
struct volbuf { u_int32_t len; vol_capabilities_attr_t caps; uuid_t uuid; } __attribute__((aligned(4), packed));
int main(int argc, char **argv) {
  for (int i = 1; i < argc; i++) {
    int fd = open(argv[i], O_RDONLY | O_DIRECTORY);
    if (fd < 0) { printf("{\"path\":\"%s\",\"open_errno\":%d}\n", argv[i], errno); continue; }
    struct stat st; fstat(fd, &st);
    struct statfs sf; fstatfs(fd, &sf);
    int mfd = open(sf.f_mntonname, O_RDONLY | O_DIRECTORY);
    struct stat mst; int same = mfd >= 0 && fstat(mfd, &mst) == 0 && mst.st_dev == st.st_dev;
    struct attrlist al = {0}; al.bitmapcount = ATTR_BIT_MAP_COUNT;
    al.volattr = ATTR_VOL_INFO | ATTR_VOL_UUID | ATTR_VOL_CAPABILITIES;
    struct volbuf vb = {0}; int rc = mfd >= 0 ? fgetattrlist(mfd, &al, &vb, sizeof vb, 0) : -1; int e = errno;
    char u[37] = "";
    if (rc == 0) { unsigned char *b = vb.uuid; snprintf(u, sizeof u, "%02X%02X%02X%02X-%02X%02X-%02X%02X-%02X%02X-%02X%02X%02X%02X%02X%02X", b[0],b[1],b[2],b[3],b[4],b[5],b[6],b[7],b[8],b[9],b[10],b[11],b[12],b[13],b[14],b[15]); }
    unsigned fmt = vb.caps.capabilities[VOL_CAPABILITIES_FORMAT], valid = vb.caps.valid[VOL_CAPABILITIES_FORMAT];
    printf("{\"path\":\"%s\",\"ino\":%llu,\"dev\":%d,\"birth\":%ld.%09ld,\"fstype\":\"%s\",\"mnt\":\"%s\",\"mount_same_dev\":%d,\"vol_rc\":%d,\"vol_errno\":%d,\"vol_uuid\":\"%s\",\"persistent_ids_valid\":%d,\"persistent_ids\":%d,\"ids64\":%d}\n",
      argv[i], (unsigned long long)st.st_ino, st.st_dev, (long)st.st_birthtimespec.tv_sec, st.st_birthtimespec.tv_nsec, sf.f_fstypename, sf.f_mntonname, same, rc, rc ? e : 0, u,
      !!(valid & VOL_CAP_FMT_PERSISTENTOBJECTIDS), !!(fmt & VOL_CAP_FMT_PERSISTENTOBJECTIDS), !!(fmt & VOL_CAP_FMT_64BIT_OBJECT_IDS));
    if (mfd >= 0) close(mfd); close(fd);
  }
}
