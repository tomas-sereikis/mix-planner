#!/bin/zsh
# A new version from this Mac: `./release.sh patch`, `minor` or `major`. Checks, builds, has Apple check it, publishes, installs.
# The folder below holds sign.keychain-db with its keychain.pass, notary.p8, and notary.env with NOTARY_KEY_ID and NOTARY_ISSUER.
set -e
cd "${0:a:h}"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
keys="${MIXPLANNER_KEYS:-$HOME/.config/mix-planner-signing}"
[[ "$1" == (patch|minor|major) ]] || { echo "patch, minor or major" >&2; exit 2 }
[[ "$(git branch --show-current)" == main && -z "$(git status --porcelain)" ]] || { echo "Everything has to be committed on main first" >&2; exit 1 }
git pull -q --ff-only
./check.sh
# The same as on GitHub, where there is only made-up music
MIXPLANNER_MADE_UP=1 nice cargo test --test window
# Until it is published the number stays what it was
trap 'git checkout -q Cargo.toml Cargo.lock' ERR INT
tag="v$(./version.sh "$1")"
security unlock-keychain -p "$(< "$keys/keychain.pass")" "$keys/sign.keychain-db"
set -a; source "$keys/notary.env"; set +a
export NOTARY_KEY="$keys/notary.p8" MACOSX_DEPLOYMENT_TARGET=12.0
export SIGN_AS=$(security find-identity -v -p codesigning "$keys/sign.keychain-db" | sed -n 's/.*"\(Developer ID Application.*\)"/\1/p' | head -1)
[[ -n "$SIGN_AS" ]] || { echo "No Developer ID in $keys" >&2; false }
nice ./bundle.sh universal
./notarize.sh
# All was checked above
git commit -qnam "Version ${tag#v}"
trap - ERR INT
git tag "$tag"
git push -q --atomic origin main "$tag"
notes=(--generate-notes)
[[ -f "docs/releases/$tag.md" ]] && notes=(--notes-file "docs/releases/$tag.md")
gh release create "$tag" Mix-Planner.zip --verify-tag --title "Mix Planner ${tag#v}" $notes
./install.sh
