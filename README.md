# vetoriza

Logos e ícones em SVG, fiéis e com poucos pontos. `vetoriza --help` lista as opções.

    vetoriza pasta/ -o vetores/           # lote; abre vetores/comparativo.html para conferir
    vetoriza julgar original.png x.svg    # nota de qualquer SVG contra a imagem
    ./medir.sh nome --fatia 0/8           # compila, testa e mede contra os SVGs da skill logo-design

Etapas: `cores` → `contorno` → `ajuste` → `montagem` → `juiz`, coordenadas por `motor`.
Fatia 0/8 foi usada para ajustar o motor; use outra para medir sem viés.

## Rodadas de melhoria

    ./placar.sh r9 1/16        # limpo + jpg, zap, print, peq, gif, medidos contra o logo limpo
    python3 dif.py r8 r9       # quem melhorou e quem piorou
    ./comparar.sh 1/16 "peq" "" "--tolerancia 0.2"
    vetoriza gabarito <svgs> --degrade --fatia 0/9

Uma mudança só fica se nenhum tipo regredir. Fatias já usadas para ajustar: 0/8, 1/16 e, em degradê, 0/9.
