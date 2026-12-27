#!/usr/bin/env bash
# Reads the robot's recipes and refuses two careless habits.
# Usage: bin/recipes.sh FOLDER
set -euo pipefail
folder=${1:?"usage: recipes.sh FOLDER"}
problems=0
complain() { echo "$1" >&2; problems=$((problems + 1)); }

shopt -s nullglob
recipes=("$folder"/*.yml "$folder"/*.yaml)
((${#recipes[@]} > 0)) || { echo "no recipes in $folder" >&2; exit 2; }
for recipe in "${recipes[@]}"; do
    grep -q '^permissions:' "$recipe" || complain "$recipe: say what the robot may do (permissions)"
    # A name such as @v7 can move to another code. The 40 digits cannot.
    while IFS= read -r line; do
        [[ $line =~ @[0-9a-f]{40}([[:space:]]|$) ]] || complain "$recipe: not pinned: $line"
    done < <(grep -E '^[[:space:]]*(-[[:space:]]+)?uses:' "$recipe" | grep -vE 'uses:[[:space:]]+\./' || true)
done
((problems == 0)) || exit 1
echo "${#recipes[@]} recipe(s) checked"
