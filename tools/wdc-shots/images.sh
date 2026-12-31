#!/bin/sh
# Draws all of docs/images again: the chosen pictures and the moving demo.
# Usage: tools/wdc-shots/images.sh, from the repository's root.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
(cd "$here" && cargo run --release --locked -- gallery ../../docs/images)
"$here/demo.sh"
