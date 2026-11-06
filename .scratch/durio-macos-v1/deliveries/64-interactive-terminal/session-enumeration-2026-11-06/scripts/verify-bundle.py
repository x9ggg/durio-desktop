"""只读核对本轮归档字节；证明文件自身不进入自引用哈希清单。"""
from pathlib import Path
import hashlib,json
O=Path(__file__).resolve().parents[1];C=O/'checks'
manifest=json.loads((C/'bundle-manifest.json').read_text())
excluded=set(manifest['excluded'])
actual={str(p.relative_to(O)) for p in O.rglob('*') if p.is_file() and str(p.relative_to(O)) not in excluded}
assert actual==set(manifest['files']), 'artifact set differs'
for rel,expected in manifest['files'].items():
 p=O/rel;assert not p.is_symlink(),rel
 assert hashlib.sha256(p.read_bytes()).hexdigest()==expected,rel
report={'verdict':'PASS','artifacts':len(actual),'manifest_sha256':hashlib.sha256((C/'bundle-manifest.json').read_bytes()).hexdigest(),'scope':'delivery archive only; no app data or process action'}
(C/'bundle-verification.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(report,ensure_ascii=False))
