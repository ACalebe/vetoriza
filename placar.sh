#!/bin/sh
# placar completo numa fatia: ./placar.sh <nome> <i/n>   (limpo + 4 estragos)
: "${GABARITO:=$HOME/.claude/skills/logo-design/assets/library/svg}"  # pasta de SVGs usada como verdade
export CARGO_BUILD_JOBS=6; n=$1; f=$2; shift 2
cargo build --release 2>&1 | grep -A7 -E "^(error|warning)" && exit 1
cargo test --release 2>&1 | grep -E "FAILED|panicked|^test result"
echo "[limpo]"; ./target/release/vetoriza gabarito "$GABARITO" -o saida/$n-limpo --nucleos 8 --fatia $f "$@" | tail -3
for e in jpg zap print peq gif; do echo "[$e]"; ./target/release/vetoriza gabarito "$GABARITO" -o saida/$n-$e --estrago $e --nucleos 8 --fatia $f "$@" | tail -2; done
