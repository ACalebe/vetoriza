#!/bin/sh
# compila, testa e mede numa fatia dos logos: ./medir.sh <nome> [opções do gabarito]
: "${GABARITO:=$HOME/.claude/skills/logo-design/assets/library/svg}"  # pasta de SVGs usada como verdade
export CARGO_BUILD_JOBS=6
n=$1; shift
cargo build --release 2>&1 | grep -A6 -E "^error" && exit 1
cargo test --release 2>&1 | grep -E "FAILED|panicked|^\s+(left|right)|fresta|^test result|^error"
exec ./target/release/vetoriza gabarito "$GABARITO" -o saida/$n --nucleos 6 "$@"
