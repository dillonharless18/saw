#!/usr/bin/env bash
set -euo pipefail
if [[ "${1:-}" == run ]]; then
  build=(build --bins)
  for arg in "${@:2}"; do
    [[ "$arg" == -- ]] && break
    build+=("$arg")
  done
  cargo "${build[@]}"
fi
exec cargo "$@"
