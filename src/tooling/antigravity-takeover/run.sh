#!/bin/bash
# Usage: run.sh [VERSION] [CASE...]. See README.md.
set -euo pipefail
version=${1:-1.5.21}
shift || true
here=$(cd "$(dirname "$0")" && pwd)
work=${AGY_TAKEOVER_DIR:-${TMPDIR:-/tmp}/antigravity-takeover}
image=python@sha256:168d3a5d10f2152f8e8d77b6843ac82c22a846cfefeef7afdf9aa630404e82a7
# AGY_TAKEOVER_ARCH (arm64 or amd64) runs another architecture's agy than
# Docker's own, emulated.
arch=${AGY_TAKEOVER_ARCH:-$(docker version --format '{{.Server.Arch}}')}
case "$arch" in
  arm64) asset=agy_cli_linux_arm64.tar.gz ;;
  # The same image's amd64 manifest: Docker keeps one platform of a digest.
  *) arch=amd64 asset=agy_cli_linux_x64.tar.gz
     image=python@sha256:e123d49d13f666b842ae2b925bf30703910481c67c89edc0a6b42e09d2b2168d ;;
esac
bin=$work/bin/$version-${asset%.tar.gz}
if [ ! -x "$bin/agy" ]; then
  rm -rf "$bin" && mkdir -p "$bin"
  api=https://api.github.com/repos/google-antigravity/antigravity-cli/releases/tags/$version
  found=$(curl -fsSL "$api" | python3 -I -c '
import json, sys
for a in json.load(sys.stdin)["assets"]:
    if a["name"] == sys.argv[1]:
        print(a["browser_download_url"], a["digest"])' "$asset")
  read -r url digest <<< "$found"
  curl -fsSL -o "$bin/agy.tar.gz" "$url"
  got=$(python3 -I -c 'import hashlib, sys; print("sha256:" + hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$bin/agy.tar.gz")
  [ -n "$digest" ] && [ "$got" = "$digest" ] || { echo "The download's digest is not GitHub's." >&2; exit 1; }
  tar -xzf "$bin/agy.tar.gz" -C "$bin" antigravity
  rm "$bin/agy.tar.gz"
  mv "$bin/antigravity" "$bin/agy"
fi
out=$work/out/$version
mkdir -p "$out"
docker pull -q --platform "linux/$arch" "$image" > /dev/null
# AGY_TAKEOVER_HELPER is a Linux build of Agent HUD's ACP helper
# (src/apps/acp) for that architecture, which the acp-helper case drives.
helper=()
[ -n "${AGY_TAKEOVER_HELPER:-}" ] && helper=(-v "$AGY_TAKEOVER_HELPER:/opt/agent-hud-acp:ro")
box=(docker run --rm --init --platform "linux/$arch" --network none --cap-drop ALL
  --security-opt no-new-privileges ${helper[@]+"${helper[@]}"}
  --pids-limit 512 --memory 6g --tmpfs /work:exec,mode=1777
  -e HOME=/work/nobody -e NEST_CAP=6 -e PYTHONDONTWRITEBYTECODE=1
  -v "$bin/agy:/opt/agy:ro" -v "$here:/harness:ro" -v "$out:/out")
# Before any agy runs: no network, no home of the host's, no sign-in.
"${box[@]}" "$image" python3 -I -c '
import glob, os, socket, sys
if any(map(os.path.exists, ("/Users", "/root/.gemini", "/work/nobody"))) or glob.glob("/home/*"):
    sys.exit("The container can see a home folder: nothing was run.")
try:
    socket.create_connection(("1.1.1.1", 443), 3)
except OSError:
    print("Isolated: no network and no home folder of the host.")
else:
    sys.exit("The container has a network: nothing was run.")'
"${box[@]}" "$image" python3 /harness/run.py "$@"
echo
echo "Evidence: $out"
