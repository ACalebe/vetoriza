#!/bin/sh
# ./comparar.sh <i/n> "<estragos>" "<opções A>" "<opções B>"...: uma linha por combinação
: "${GABARITO:=$HOME/.claude/skills/logo-design/assets/library/svg}"  # pasta de SVGs usada como verdade
f=$1; es=$2; shift 2
for e in $es; do for o in "$@"; do
  echo "$e [$o] $(./target/release/vetoriza gabarito "$GABARITO" -o saida/x --estrago $e --fatia $f --nucleos 8 $o 2>&1 | tail -2 | sed 's/mediana: desvio [0-9.]* px · //; s/ · juiz.*//' | tr '\n' ' ')"
done; done
