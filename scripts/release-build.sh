readonly SIGNING_VARIABLES=(APPLE_SIGNING_IDENTITY APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_KEY APPLE_API_KEY_PATH APPLE_API_ISSUER)

uncommitted_changes_in() {
  [[ -n "$(git -C "$1" status --porcelain --untracked-files=no)" ]]
}

commit_of() {
  git -C "$1" rev-parse --short=12 HEAD
}

release_build() {
  local checkout="$1" commit="$2" unset_signing=() variable
  shift 2
  for variable in "${SIGNING_VARIABLES[@]}"; do unset_signing+=(-u "$variable"); done
  (cd "$checkout" && env "${unset_signing[@]}" VITE_SAW_COMMIT="$commit" ./node_modules/.bin/tauri build "$@" --bundles app) || return 1
  ! uncommitted_changes_in "$checkout" && [[ "$(commit_of "$checkout")" == "$commit" ]]
}
