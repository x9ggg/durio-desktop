#include <stdio.h>
#include <sys/stat.h>
#include <sys/mount.h>
#include <sys/attr.h>
#include <errno.h>
#include <unistd.h>
#include <uuid/uuid.h>
struct b { u_int32_t len; dev_t dev; uuid_t uuid; } __attribute__((aligned(4), packed));
int main(int c, char **v) { for (int i = 1; i < c; i++) {
  struct stat st; stat(v[i], &st); struct statfs sf; statfs(v[i], &sf);
  struct attrlist al = {0}; al.bitmapcount = ATTR_BIT_MAP_COUNT; al.commonattr = ATTR_CMN_DEVID; al.volattr = ATTR_VOL_INFO | ATTR_VOL_UUID;
  struct b out = {0}; int rc = getattrlist(sf.f_mntonname, &al, &out, sizeof out, 0);
  printf("%s st_dev=%d fsid0=%d fsid1=%d rc=%d errno=%d len=%u devid=%d uuid0=%02X%02X\n", v[i], st.st_dev, sf.f_fsid.val[0], sf.f_fsid.val[1], rc, rc?errno:0, out.len, out.dev, out.uuid[0], out.uuid[1]); } }
