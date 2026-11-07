"""Metadata-only snapshot for exact, explicitly named Rust incremental roots."""
from collections import Counter, defaultdict
from contextlib import ExitStack
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import sys

WORKTREES = Path("/Users/nineofour/.codex/worktrees")
SHARED = WORKTREES / "durio-p1-mutator-sweep/Durio-desktop/target/mutator-target/debug/incremental"
LOCAL_TREES = (
    "durio-p1-55-probe-nonblocking", "durio-p1-55-remaining-measurement",
    "durio-p1-56-event-measurement", "durio-p1-61-f1-measurement",
    "durio-p1-61-remaining-prep", "durio-p1-72-user-release",
    "durio-p1-74-tier-a", "durio-p1-fix-64-isolated-session",
    "durio-p1-fix-68-requirement-view", "durio-p1-remaining",
    "durio-p1-fix-50-child-report", "durio-p1-fix-50-sweep",
    "durio-p1-fix-51-model-identity", "durio-p1-fix-51-sweep",
    "durio-p1-fix-51-workspace-owner", "durio-p1-fix-52-sweep",
    "durio-p1-fix-53-sweep", "durio-p1-fix-54-sweep",
    "durio-p1-fix-57-recording-failure", "durio-p1-fix-58-sweep",
    "durio-p1-fix-59-fixture-readiness", "durio-p1-fix-59-group-eperm",
    "durio-p1-fix-59-remaining", "durio-p1-fix-59-sweep",
    "durio-p1-fix-59-writer-ready", "durio-p1-fix-61-gate-recording",
    "durio-p1-fix-62-sweep", "durio-p1-fix-63-sweep",
    "durio-p1-fix-64-crap", "durio-p1-fix-64-session",
    "durio-p1-fix-71-usage-metrics", "durio-p1-fix-75-service-prices",
    "durio-p1-t65", "durio-p1-t66", "durio-p1-t69",
    "durio-p1-t70", "durio-p1-t72", "durio-p1-t75",
)
CRATE = re.compile(r"[a-z0-9_]+-[0-9a-z]+")
GENERATION = re.compile(r"s-[0-9a-z]+-[0-9a-z]+-[0-9a-z]+")
LOCK = re.compile(r"s-[0-9a-z]+-[0-9a-z]+\.lock")
CACHE_FILE = re.compile(r"(?:dep-graph\.bin|query-cache\.bin|work-products\.bin|metadata\.rmeta|[0-9a-z]+\.o)")
FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW

def utc(ts):
    return datetime.fromtimestamp(ts, timezone.utc).isoformat()

def metadata(st):
    return dict(
        device=st.st_dev, inode=st.st_ino, uid=st.st_uid, gid=st.st_gid,
        mode=oct(st.st_mode), nlink=st.st_nlink, size=st.st_size,
        blocks512=st.st_blocks, birthUtc=utc(st.st_birthtime), birthEpoch=st.st_birthtime,
        modifiedNs=st.st_mtime_ns, modifiedUtc=utc(st.st_mtime), changedNs=st.st_ctime_ns,
    )

def describe_crate(path, root_fd, name, initial, inherited_device):
    entries = []
    problems = []
    generations = []
    seen_uids = {initial.st_uid}
    foreign_devices = set()
    inode_paths = defaultdict(list)
    file_types = Counter()
    logical = allocated = file_count = 0

    def add(relative, st):
        nonlocal logical, allocated, file_count
        entries.append((relative, metadata(st)))
        seen_uids.add(st.st_uid)
        if st.st_dev != inherited_device:
            foreign_devices.add(st.st_dev)
        if stat.S_ISREG(st.st_mode):
            logical += st.st_size
            allocated += st.st_blocks * 512
            file_count += 1
            file_types[Path(relative).suffix] += 1
            inode_paths[(st.st_dev, st.st_ino)].append((relative, st.st_nlink))

    def visit(dir_fd, prefix):
        before = metadata(os.fstat(dir_fd))
        with os.scandir(dir_fd) as scan:
            names = sorted(entry.name for entry in scan)
        for child in names:
            relative = child if not prefix else prefix + "/" + child
            try:
                st = os.stat(child, dir_fd=dir_fd, follow_symlinks=False)
                add(relative, st)
                if stat.S_ISDIR(st.st_mode) and not prefix and GENERATION.fullmatch(child) and not child.endswith("-working") and st.st_dev == inherited_device:
                    start = len(entries)
                    session_fd = os.open(child, FLAGS, dir_fd=dir_fd)
                    try:
                        if (os.fstat(session_fd).st_dev, os.fstat(session_fd).st_ino) != (st.st_dev, st.st_ino):
                            problems.append(f"generation changed on open: {relative}")
                        else:
                            visit(session_fd, relative)
                    finally:
                        os.close(session_fd)
                    session_files = [m for r, m in entries[start:] if stat.S_ISREG(int(m["mode"], 8))]
                    generations.append({
                        "name": child, "directory": metadata(st), "files": len(session_files),
                        "allocatedBytesEstimate": sum(m["blocks512"] * 512 for m in session_files),
                        "oldestFileBirthUtc": min((m["birthUtc"] for m in session_files), default=None),
                        "newestFileBirthUtc": max((m["birthUtc"] for m in session_files), default=None),
                        "newestFileModifiedUtc": max((m["modifiedUtc"] for m in session_files), default=None),
                    })
                elif stat.S_ISREG(st.st_mode) and (CACHE_FILE.fullmatch(child) if prefix else LOCK.fullmatch(child) and st.st_size == 0):
                    pass
                else:
                    problems.append(f"unexpected entry: {relative} ({oct(st.st_mode)})")
            except OSError as exc:
                problems.append(f"entry unavailable: {relative} ({exc.errno})")
        if before != metadata(os.fstat(dir_fd)):
            problems.append(f"directory metadata changed during read: {prefix or '.'}")

    try:
        if stat.S_ISDIR(initial.st_mode) and initial.st_dev == inherited_device and CRATE.fullmatch(name):
            fd = os.open(name, FLAGS, dir_fd=root_fd)
            try:
                if (os.fstat(fd).st_dev, os.fstat(fd).st_ino) != (initial.st_dev, initial.st_ino):
                    problems.append("crate directory identity changed on open")
                else:
                    visit(fd, "")
            finally:
                os.close(fd)
        else:
            problems.append("unexpected crate directory type or name")
    except OSError as exc:
        problems.append(f"crate unavailable: {exc.errno}")

    external = sorted(
        relative
        for paths in inode_paths.values()
        if any(nlink != len(paths) for relative, nlink in paths)
        for relative, nlink in paths
    )
    entries.sort(key=lambda item: item[0])
    digest = hashlib.sha256(json.dumps(entries, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    return dict(
        path=str(path / name), directory=metadata(initial), files=file_count,
        logicalBytesEstimate=logical, allocatedBytesEstimate=allocated, childUids=sorted(seen_uids),
        foreignDevices=sorted(foreign_devices), cacheFileExtensions=dict(file_types),
        fileEntriesWithOutsideHardlinks=len(external), outsideHardlinkExamples=external[:4],
        unexpectedEntriesOrRaces=problems, childMetadataSha256=digest, generations=generations,
    )

def snapshot(path):
    started = utc(datetime.now(timezone.utc).timestamp())
    with ExitStack() as close:
        fd = os.open("/", FLAGS)
        close.callback(os.close, fd)
        for part in path.parts[1:]:
            try:
                fd = os.open(part, FLAGS, dir_fd=fd)
            except OSError as exc:
                return dict(path=str(path), startedAt=started, missingOrUnsafeAt=part, errno=exc.errno)
            close.callback(os.close, fd)
        initial = metadata(os.fstat(fd))
        with os.scandir(fd) as scan:
            names = sorted(entry.name for entry in scan)
        rows, errors = [], []
        for name in names:
            try:
                st = os.stat(name, dir_fd=fd, follow_symlinks=False)
                rows.append(describe_crate(path, fd, name, st, initial["device"]))
            except OSError as exc:
                errors.append(dict(name=name, errno=exc.errno))
        return dict(
            path=str(path), startedAt=started, finishedAt=utc(datetime.now(timezone.utc).timestamp()),
            rootDirectory=initial, rootMetadataStable=(initial == metadata(os.fstat(fd))),
            rootEntryErrors=errors, rows=rows,
        )

mode = sys.argv[1]
assert mode in {"shared", "local"}
paths = [SHARED] if mode == "shared" else [
    WORKTREES / name / "Durio-desktop/target/debug/incremental" for name in LOCAL_TREES
]
json.dump([snapshot(path) for path in paths], sys.stdout, ensure_ascii=False, indent=2)
print()
