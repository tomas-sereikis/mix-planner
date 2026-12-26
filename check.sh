#!/bin/zsh
# Everything that has to be right before a commit
set -e
cd "${0:a:h}"
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
long=$(wc -l src/**/*.rs tests/**/*.rs examples/*.rs | awk '$1 > 600 && $2 != "total"')
[[ -z "$long" ]] || { echo "Longer than 600 lines:\n$long"; exit 1 }
# After everything else, so that music played meanwhile does not break up
nice cargo clippy --all-targets -- -D warnings
nice cargo test
