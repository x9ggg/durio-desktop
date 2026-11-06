from pathlib import Path
import subprocess
W=Path.cwd();O=W/'.scratch/durio-macos-v1/deliveries/64-interactive-terminal/session-enumeration-2026-11-06'
python=Path.home()/'.local/share/uv/tools/mutator/bin/python'
for name in ['enumeration','signal','session-control','supervisor','host']:
 subprocess.run([str(python),str(O/'scripts/canonical.py'),str(O/f'plans/canonical-{name}.json')],cwd=W,check=True)
