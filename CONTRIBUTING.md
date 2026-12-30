# Contributing / Como contribuir

English and Portuguese are both welcome. / Português e inglês são bem-vindos.

## English

**No code needed:** open a "Bad result" issue with a logo that came out wrong. Only send images you are allowed to make public.

**Code:**

1. Comment on the issue you want, so two people don't do the same work.
2. Get the reference logos (CC0) and the tools (ImageMagick, Potrace):

       git clone --depth 1 https://github.com/gilbarbara/logos ../logos
       export GABARITO=../logos/logos

3. Measure before and after your change, on the same slice:

       ./placar.sh before 2/16
       ./placar.sh after 2/16
       python3 dif.py before after

4. Run `cargo test --release` and open a pull request with the output of `dif.py`.

**The rule:** a change goes in when it improves something and no input type gets worse.
Slices depend on the folder's contents, so compare only runs made with the same copy of the logos.

Pipeline, one file each in `src/`: `cores` (colors), `degrade` (gradients), `contorno` (outlines), `ajuste` (curve fitting), `montagem` (SVG assembly), `juiz` (scoring), run by `motor`. Names and comments are in Portuguese; ask if anything is unclear.

## Português

**Sem código:** abra uma issue "Resultado ruim" com um logo que saiu errado. Só envie imagem que possa ficar pública.

**Código:** siga os mesmos passos acima: comente na issue, meça antes e depois na mesma fatia, rode os testes e cole a saída do `dif.py` no pull request.

**A regra:** a mudança entra quando melhora alguma coisa e nenhum tipo de entrada piora.
