#!/usr/bin/env python3
import os, sys
args = sys.argv[1:]
if '--test' in args and '--crate-name' in args and args[args.index('--crate-name') + 1] == 'durio_platform':
    args += ['-C', 'instrument-coverage']
os.execv(args[0], args)
