from pathlib import Path
import subprocess, json, datetime, os
ROOT=Path('/tmp/durio-61-55-archives-merger-20261107-5fmpqs8i')
INT=Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
def run(label, argv, cwd=INT, ok=(0,), env_overrides=None):
    d=ROOT/'commands'/label
    d.mkdir()
    start=datetime.datetime.now(datetime.timezone.utc).isoformat()
    env=os.environ.copy()
    if env_overrides: env.update(env_overrides)
    result=subprocess.run(argv,cwd=str(cwd),stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    (d/'stdout.txt').write_bytes(result.stdout)
    (d/'stderr.txt').write_bytes(result.stderr)
    record={'argv':argv,'cwd':str(cwd),'startedAt':start,'finishedAt':datetime.datetime.now(datetime.timezone.utc).isoformat(),'exitCode':result.returncode,'allowedExitCodes':list(ok),'environmentOverrides':env_overrides or {}}
    record.update({'stdoutSha256':__import__('hashlib').sha256(result.stdout).hexdigest(),'stderrSha256':__import__('hashlib').sha256(result.stderr).hexdigest()})
    (d/'result.json').write_text(json.dumps(record,indent=2)+'\n')
    if result.returncode not in ok: raise RuntimeError(str(record)+'\n'+result.stderr.decode(errors='replace'))
    return result.stdout
