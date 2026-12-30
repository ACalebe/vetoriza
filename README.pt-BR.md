# vetoriza

[English](README.md) · **Português**

Transforma logos e ícones (PNG, JPG, WebP) em SVG fiel e com poucos pontos, em lote.
Motor em Rust, sem IA paga nem serviço externo: tudo roda na sua máquina.

![Original, vetor e pontos](docs/demo/demo.png)

*Imagem original, vetor gerado e seus 28 pontos.*

## Instalar

Precisa do [Rust](https://rustup.rs).

    git clone https://github.com/ACalebe/vetoriza
    cd vetoriza
    cargo install --path .

## Usar

    vetoriza pasta/ -o vetores/           # lote; abra vetores/comparativo.html para conferir
    vetoriza logo.png -o vetores/ --sem-fundo
    vetoriza julgar original.png x.svg    # nota de qualquer SVG contra a imagem
    vetoriza --help                       # todas as opções

Cada vetor é renderizado e comparado com a imagem. Sai `ok` quando passa e `REVISAR` quando vale olhar.

## Como está

Medido com logos oficiais em SVG, fora dos usados para ajustar o motor:

| Entrada | Resultado |
|---|---|
| PNG limpo | 251 de 273 aprovados |
| JPG | 60 de 68 bons |
| Imagem pequena (cerca de 260 px) | 65 de 68 bons |
| PNG com degradê linear | 16 de 20 aprovados |

No PNG limpo, a quantidade de pontos fica perto da do SVG oficial.
Os estragos (JPG, imagem pequena) são simulados; falta medir com mais arquivos do mundo real.

## O que falta

- Degradê radial (hoje vira faixas de cor) e degradê em JPG.
- Imagem pequena: tons claros sutis e detalhes minúsculos podem se perder.
- Linhas de cerca de 1 px.
- Simetria exata.

Foto e textura não são o alvo.

## Usar com o Claude Code

A skill em `skill/vetorizar` ensina o Claude a rodar o motor e corrigir o que ele reprovar:

    cp -R skill/vetorizar ~/.claude/skills/

## Desenvolver

Etapas: `cores` + `degrade` → `contorno` → `ajuste` → `montagem` → `juiz`, coordenadas por `motor`.

As medições usam uma pasta de SVGs como verdade, além do ImageMagick e do Potrace:

    git clone --depth 1 https://github.com/gilbarbara/logos ../logos   # SVGs em CC0
    export GABARITO=../logos/logos
    cargo test --release
    ./placar.sh r9 1/16        # limpo + jpg, zap, print, peq, gif, medidos contra o logo limpo
    python3 dif.py r8 r9       # quem melhorou e quem piorou
    ./comparar.sh 1/16 "peq" "" "--tolerancia 0.2"

Uma mudança só fica se nenhum tipo regredir. Fatias já usadas para ajustar, a evitar na validação:
0/8, 1/16, 4/16 e, em degradê, 0/9.

## Participar

Logo que saiu ruim já ajuda muito: abra uma issue com a imagem. Para código, veja o [CONTRIBUTING](CONTRIBUTING.md).

## Licença

[MIT](LICENSE)
