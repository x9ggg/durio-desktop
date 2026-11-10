#!/bin/bash
# axdiag.sh SNAPSHOT.json OUT.tsv : elements of the 启动诊断 section (between heading and next heading)
jq -r '.snapshot_id as $s | .elements | (map(.label=="启动诊断" and .role=="AXHeading") | index(true)) as $a | .[$a:] | (.[1:] | map(.role=="AXHeading") | index(true)) as $b | .[: ($b+1)] | .[] | [$s, (.element_index//"-"), .role, (.label//""), (.value//""), ((.enabled // .is_enabled // "") | tostring)] | @tsv' "$1" > "$2"
