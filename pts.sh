#!/bin/sh
# ./pts.sh <rodada> <nome...>: prancha com os nós
d=saida/$1; shift; mkdir -p saida/_p; rm -f saida/_p/*.png
for n in "$@"; do sed 's/<svg \([^>]*\)>/<svg \1><rect width="100%" height="100%" fill="#333" stroke="none"\/>/' $d/$n.pontos.svg > saida/_p/$n.svg; ./target/release/vetoriza png saida/_p/$n.svg saida/_p/$n.png; done
magick montage saida/_p/*.png -tile 3x -geometry 520x520+4+4 saida/pts.png
