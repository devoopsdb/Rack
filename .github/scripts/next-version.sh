#!/usr/bin/env bash
set -euo pipefail

manual="${INPUT_VERSION:-}"
latest_tag="$(git tag --list 'v*' --sort=-v:refname | head -n 1 || true)"

if [[ -n "$manual" ]]; then
  if [[ ! "$manual" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Invalid version input: expected x.y.z" >&2
    exit 1
  fi
  version="$manual"
elif [[ -z "$latest_tag" ]]; then
  version="1.0.0"
else
  if [[ ! "$latest_tag" =~ ^v([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
    echo "Latest tag is not a valid semver tag: $latest_tag" >&2
    exit 1
  fi
  major="${BASH_REMATCH[1]}"
  minor="${BASH_REMATCH[2]}"
  version="${major}.$((minor + 1)).0"
fi

tag="v${version}"
skip="false"
if git tag --list "$tag" | grep -q .; then
  skip="true"
fi

output="${GITHUB_OUTPUT:-/dev/stdout}"
{
  echo "version=${version}"
  echo "tag=${tag}"
  echo "skip=${skip}"
} >> "$output"
