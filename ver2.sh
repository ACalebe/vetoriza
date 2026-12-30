#!/bin/sh
# ./ver2.sh <rodada-tipo/nome>...: tiras de rodadas diferentes empilhadas em saida/ver.png
l=""; for x in "$@"; do l="$l saida/$x.tira.png"; done
magick $l -resize 1200x300 -background '#ccc' -append saida/ver.png
