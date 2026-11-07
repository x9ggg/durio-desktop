"""Bind the actual Cargo JSON artifact and compile-time test source to its frozen bytes."""
import gzip
import hashlib
import json
from pathlib import Path
import shutil
import sys


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def record(folder, root):
    receipt = json.loads((folder / "receipt.json").read_text())
    for name, digest in receipt["artifacts"].items():
        assert sha(folder / name) == digest
    stdout = (folder / "stdout.txt").read_text()
    items = []
    for line in stdout.splitlines():
        if not line.startswith("{"):
            continue
        try:
            item = json.loads(line)
        except json.JSONDecodeError:
            continue
        if item.get("reason") == "compiler-artifact" and item["package_id"].startswith("path+"):
            items.append(item)
    hosts = [item for item in items if item.get("executable") and item["target"]["name"] == "durio-desktop"]
    host, = hosts
    assert host["manifest_path"] == str(root / "apps/desktop/src-tauri/Cargo.toml")
    assert host["target"]["src_path"] == str(root / "apps/desktop/src-tauri/src/main.rs")
    assert host["package_id"].startswith("path+file://" + str(root / "apps/desktop/src-tauri") + "#")
    assert host["profile"]["test"] and host["features"] == []
    for item in items:
        assert Path(item["manifest_path"]).is_relative_to(root)
        assert Path(item["target"]["src_path"]).resolve().is_relative_to(root)
    binary = Path(host["executable"])
    digest = sha(binary)
    archives = Path(__file__).resolve().parent / "binaries"
    archives.mkdir(exist_ok=True)
    archive = archives / (digest + ".gz")
    if not archive.exists():
        with binary.open("rb") as source, archive.open("xb") as target:
            with gzip.GzipFile(fileobj=target, mode="wb", compresslevel=1, mtime=0) as compressed:
                shutil.copyfileobj(source, compressed)
    with gzip.open(archive, "rb") as stream:
        assert hashlib.file_digest(stream, "sha256").hexdigest() == digest
    dep_info = binary.with_name(binary.name + ".d")
    copied_dep_info = folder / dep_info.name
    assert not copied_dep_info.exists()
    shutil.copyfile(dep_info, copied_dep_info)
    manifest_dir = str(root / "apps/desktop/src-tauri")
    assert "# env-dep:CARGO_MANIFEST_DIR=" + manifest_dir in dep_info.read_text()
    source_markers = [line for line in stdout.splitlines() if line.startswith("file_gate_compiled_manifest_dir: ")]
    if source_markers:
        assert source_markers == ["file_gate_compiled_manifest_dir: " + manifest_dir]
    data = {
        "state": "ACTUAL_CARGO_ARTIFACT_BOUND",
        "receiptSha256": sha(folder / "receipt.json"),
        "root": str(root),
        "host": host,
        "binary": str(binary),
        "binarySha256": digest,
        "archive": str(archive),
        "archiveSha256": sha(archive),
        "depInfoSha256": sha(copied_dep_info),
        "compiledSourceMarkers": source_markers,
        "localArtifacts": [
            {"artifact": item, "files": {name: sha(Path(name)) for name in item["filenames"]}}
            for item in items
        ],
    }
    destination = folder / "artifact-binding.json"
    assert not destination.exists()
    destination.write_text(json.dumps(data, indent=2) + "\n")
    return data


if __name__ == "__main__":
    data = record(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
    print(json.dumps({key: data[key] for key in ["state", "binarySha256", "compiledSourceMarkers"]}))
