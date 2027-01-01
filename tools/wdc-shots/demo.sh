#!/bin/sh
# Draws the moving demo again: the frames, then one animated WebP of them with ffmpeg.
# Usage: tools/wdc-shots/demo.sh [OUT.webp], from the repository's root.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:-$here/../../docs/images/readme/demo.webp}")
frames=$(mktemp -d)
trap 'rm -rf "$frames"' EXIT
(cd "$here" && cargo run --release --locked -- demo "$frames")
mkdir -p "$(dirname "$out")"
(cd "$frames" && ffmpeg -hide_banner -loglevel error -y -f concat -i frames.txt -fps_mode passthrough \
    -c:v libwebp_anim -lossless 1 -compression_level 6 -loop 0 -an "$out")
echo "$out: $(wc -c <"$out") bytes"
