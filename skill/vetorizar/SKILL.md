---
name: vetorizar
description: Vetoriza logos e ícones (PNG, JPG, WebP) em SVG fiel e com poucos pontos, uma imagem ou pastas inteiras em segundos. Use quando pedirem "vetoriza isso", "passa esse logo para SVG", "transforma em vetor", "preciso desse logo editável", ou quando um logo só existir em bitmap e for preciso em vetor. Não serve para foto nem para criar logo novo.
---

# Vetorizar

O motor `vetoriza` (Rust) faz as curvas. Você roda, olha o resultado e resolve só o que ele reprovou.
**Nunca desenhe coordenadas no olho** quando o motor puder fazê-lo.

O comando `vetoriza` precisa estar no PATH. Instalação: `cargo install --path .` na raiz do repositório.

## Fluxo

1. Rode o lote todo de uma vez:
   `vetoriza <pasta ou arquivos> -o <pasta>/vetores`
   - Logo em fundo branco para usar sobre outras cores: acrescente `--sem-fundo`.
     Os miolos das letras que tiverem a cor do fundo também ficam vazados, o que normalmente é o certo.
     Se um branco fizer parte do desenho, não use; apague só a forma do fundo no SVG.
2. Leia a saída. `ok` = aprovado pelo juiz. `REVISAR` = olhe.
3. Para cada `REVISAR`, veja em `resultado.json` as `manchas` ([x0,y0,x1,y1,pixels]) e compare as imagens
   (`vetoriza png vetor.svg saida.png` renderiza). Muitos reprovados já estão iguais a olho nu: se for o caso,
   aceite e diga isso.
4. Se houver erro visível, aplique a tabela, rode só aquela imagem e confira com
   `vetoriza julgar original.png vetor.svg`.
5. Mesmo nos aprovados, olhe `comparativo.html` ou uma amostra antes de entregar.
6. Entregue a pasta e diga: quantos aprovados, quais ajustou e o que ficou imperfeito.

## O que fazer com cada defeito

| Defeito | Ação |
|---|---|
| Cor repetida em tons quase iguais | `--juntar 0.12` (até 0.2) ou `--cores N` com o número real |
| Duas cores legítimas viraram uma, ou tom claro sumiu no branco | `--juntar 0.1` em JPG, `--juntar 0.04` em PNG |
| Detalhe pequeno sumiu | `--cisco 1` |
| Pontinhos soltos | `--cisco 20` |
| Pontos demais, curva tremida | `--tolerancia 0.6` (até 1.0) |
| Curva passa longe do original | `--tolerancia 0.2` |
| Degradê virou faixas (radial ou irregular; o linear sai sozinho) | `--cores N` baixo e troque o `fill` por `<radialGradient>`, lendo as cores no original |
| Letra deformada por imagem ruim | identifique a fonte; com certeza dela, refaça o texto; senão peça arquivo melhor |
| Linha de ~1 px falhada | tente `--ampliar 3`; se não bastar, peça imagem maior; se não houver, refaça como `stroke` com a espessura medida |

Editou o SVG à mão: sempre rode `vetoriza julgar` depois. Se a nota piorou, desfaça.

## Limites, para dizer com franqueza

- Foto e textura não são o alvo: o resultado vira faixas de cor.
- Degradê linear é reconstruído; radial, não. Em JPG o degradê sai pior que em PNG.
- Imagem pequena: as curvas saem lisas, mas tons claros sutis e detalhes minúsculos podem sumir sem o juiz notar. Olhe ampliado.
- Imagem com menos de ~250 px sai fiel, mas com mais pontos.
- Se a marca é conhecida, procure antes o SVG oficial: é melhor que qualquer vetorização.
