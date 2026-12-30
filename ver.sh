#!/bin/sh
# ./ver.sh <rodada> <nome...>: empilha as tiras em saida/ver.png
d=saida/$1; shift; l=""; for n in "$@"; do l="$l $d/$n.tira.png"; done
magick $l -resize 900x300 -append saida/ver.png
