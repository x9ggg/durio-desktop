"""native-final 共用常量与校验。导入时不启动、不构建、不写任何文件。

所有候选相关值（commit／tree、普通 hook 产物路径与 SHA-256、根目录、bundle ID）只来自
`--params` 指定的 JSON，经 `guard.py bind` 校验后写入锁定副本；后续脚本只接受与锁定副本字节一致的参数。
"""
import hashlib
import json
import os
import pwd
import re
import stat
from pathlib import Path

HERE = Path(__file__).resolve().parent
DELIVERY = HERE.parent
TEST_MARKER = "durio-native-final-20261109"
PROFILES = ("normal", "blocked")
# 壳专用包名，与普通产品的 durio-desktop／durio-platform／durio-supervisor 明确区分。
N_BINARY = "durio-desktop-nf"
N_PLATFORM = "durio-platform-nf"
N_SUPERVISOR_LIB = "durio-supervisor-nf"
N_PRODUCT = "DurioNativeFinal"
A_PRODUCT = "durio"
DEFAULT_ID = "app.durio.desktop.dev"
SOCKETS = ("activate.sock", "supervisor.sock", "gateway.sock")
SOCKET_BUDGET = 104  # Darwin sun_path 上限（含结尾 NUL），实际路径必须 < 104 UTF-8 字节。
HEX40 = re.compile(r"[0-9a-f]{40}")
HEX64 = re.compile(r"[0-9a-f]{64}")
BASE_RE = re.compile(r"/private/tmp/[a-z0-9]{3,12}")
ID_RE = re.compile(r"app\.durio\.t[a-z0-9]{3,16}")
PARAM_KEYS = {
    "intRepo", "candidateCommit", "candidateTree", "hookCommit", "hookTree",
    "hookBinding", "hookBindingSha256", "supervisor", "desktopTestBinary",
    "base", "targetDir", "nIdentifier", "markerTtlSeconds", "heavyLock", "evidenceRoot", "sidecars",
}


def sha(path):
    with Path(path).open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def bind(path, value):
    """只新建，不覆盖既有证据。"""
    with Path(path).open("x") as f:
        json.dump(value, f, ensure_ascii=False, indent=2, sort_keys=True)
        f.write("\n")


def real_home():
    """账户记录中的主目录（不随 HOME 变）。只用于禁区词法比较，不读取其下内容。"""
    return Path(pwd.getpwuid(os.getuid()).pw_dir)


def forbidden_roots():
    home = real_home()
    return [
        home / "Library/Application Support" / DEFAULT_ID,
        home / "Library/Caches" / DEFAULT_ID,
        home / "Library/WebKit" / DEFAULT_ID,
        home / "Library/Keychains",
        home / "Library",
    ]


def lexically_inside(path, root):
    path, root = Path(os.path.normpath(path)), Path(os.path.normpath(root))
    return path == root or root in path.parents


def check_params(raw):
    """边界校验：形状、正则与禁区。只做词法与 stat，不打开禁区内文件。"""
    if set(raw) != PARAM_KEYS:
        raise ValueError(f"params keys mismatch: {sorted(set(raw) ^ PARAM_KEYS)}")
    for key in ("candidateCommit", "candidateTree", "hookCommit", "hookTree"):
        if not HEX40.fullmatch(raw[key]):
            raise ValueError(f"{key} must be a full 40-hex object id")
    for key in ("supervisor", "desktopTestBinary"):
        item = raw[key]
        if set(item) != {"path", "sha256"} or not HEX64.fullmatch(item["sha256"]):
            raise ValueError(f"{key} must be {{path, sha256}}")
    if not HEX64.fullmatch(raw["hookBindingSha256"]):
        raise ValueError("hookBindingSha256 must be 64-hex")
    if not BASE_RE.fullmatch(raw["base"]):
        raise ValueError("base must be a short /private/tmp/<3-12 lowercase> path")
    if not ID_RE.fullmatch(raw["nIdentifier"]) or raw["nIdentifier"] == DEFAULT_ID:
        raise ValueError("nIdentifier must be a unique app.durio.t<suffix> id")
    ttl = raw["markerTtlSeconds"]
    if not isinstance(ttl, int) or not 60 <= ttl <= 3600:
        raise ValueError("markerTtlSeconds must be an int in [60, 3600]")
    for key in ("intRepo", "targetDir", "heavyLock", "evidenceRoot", "hookBinding", "sidecars"):
        if not Path(raw[key]).is_absolute():
            raise ValueError(f"{key} must be absolute")
    for key in ("base", "targetDir", "evidenceRoot"):
        for root in forbidden_roots():
            if lexically_inside(raw[key], root):
                raise ValueError(f"{key} lies inside a forbidden area")
    if lexically_inside(raw["targetDir"], raw["base"]):
        raise ValueError("targetDir must be separate from base (base is fully owned scratch)")
    return raw


def load_params(path):
    """读取参数并核对与 bind 时锁定的字节一致。"""
    path = Path(path)
    raw = check_params(json.loads(path.read_text()))
    lock = Path(raw["base"]) / "params.lock.json"
    if not lock.is_file() or lock.is_symlink():
        raise ValueError("params not bound yet: run guard.py bind first")
    locked = json.loads(lock.read_text())
    if locked["paramsSha256"] != sha(path) or locked["params"] != raw:
        raise ValueError("params changed after bind")
    return raw


def layout(params):
    """全部私有路径。数据区等目录名刻意很短，保证三个 Unix socket 都在预算内。"""
    base = Path(params["base"])
    n_id = params["nIdentifier"]
    profiles = {}
    for name in PROFILES:
        root = base / "n" / name
        profiles[name] = {
            "root": root,
            "home": root / "home",
            "account": root / "acct",
            "keychains": root / "acct/Library/Keychains",
            "data": root / "data",
            "config": root / "cfg",
            "localData": root / "ldata",
            "cache": root / "cache",
            "log": root / "log",
            "out": base / f"out-{name}",
            "profraw": base / "prof" / name,
            "tmp": root / "tmp",
            "webview": root / "webview.json",
        }
    return {
        "base": base,
        "id": n_id,
        "marker": base / "marker.json",
        "src": base / "src",
        "srcN": base / "src-n",
        "work": base / "work",
        "stage": base / "work/stage",
        "gateway": base / "work/gateway",
        "frozenA": base / "a" / f"{A_PRODUCT}.app.frozen-unsigned",
        "bundleN": base / "n" / f"{N_PRODUCT}.app",
        "binaryN": base / "n" / f"{N_PRODUCT}.app/Contents/MacOS/{N_BINARY}",
        "supervisorN": base / "n" / f"{N_PRODUCT}.app/Contents/MacOS/durio-supervisor",
        "workspace": base / "ws",
        "holder": base / "holder",
        "profiles": profiles,
    }


def socket_budget(data):
    return {name: len(os.fsencode(Path(data) / "run" / name)) for name in SOCKETS}


def inside(base, path):
    """路径必须在 base 内，且任何祖先都不是 symlink；不跟随链接。"""
    base, path = Path(base), Path(path)
    if not lexically_inside(path, base):
        raise ValueError(f"path escaped base: {path}")
    for parent in [path, *path.parents]:
        if parent == base:
            break
        if parent.is_symlink():
            raise ValueError(f"symlink in path refused: {parent}")
    return path


def owned_dir(path):
    info = Path(path).lstat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o022:
        raise ValueError(f"must be an owned, non-symlink, non-group/other-writable dir: {path}")


def owned_file(path):
    info = Path(path).lstat()
    if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o022:
        raise ValueError(f"must be an owned regular file: {path}")
