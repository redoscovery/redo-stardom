#!/usr/bin/env bash
# Generate raw art with codex CLI image generation.
# Usage: tools/art/gen.sh <name>...   (prompt: tools/art/prompts/<name>.txt)
# A prompt file may start with a line "ref: <path> [<path>...]" (repo-relative reference images).
# Output: tools/art/raw/<name>.png (git-ignored; run tools/pixelize.py afterwards).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ART="$ROOT/tools/art"
mkdir -p "$ART/raw"
STYLE="$(cat "$ART/style.txt")"
for name in "$@"; do
  file="$ART/prompts/$name.txt"
  refs=()
  body="$(cat "$file")"
  if [[ "$(head -1 "$file")" == ref:* ]]; then
    for r in $(head -1 "$file" | cut -d: -f2-); do refs+=(--image "$ROOT/$r"); done
    body="$(tail -n +2 "$file")"
  fi
  out="$ART/raw/$name.png"
  rm -f "$out"
  prompt="Use your image generation tool to create exactly ONE image. $STYLE
$body
Copy the generated image file to $out (create no other files) and print that path."
  (cd "$ART/raw" && codex exec --skip-git-repo-check -s workspace-write "${refs[@]}" -- "$prompt" < /dev/null > "$ART/raw/$name.log" 2>&1) || true
  if [[ -f "$out" ]]; then echo "ok   $name"; else echo "FAIL $name (see raw/$name.log)"; fi
done
