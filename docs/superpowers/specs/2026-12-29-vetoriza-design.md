# vetoriza: vetorização de logos em lote

Aprovado em 2026-12-29.

**Objetivo:** pasta de logos/ícones → SVGs fiéis, com o mínimo de pontos, em segundos.

**Metas (a medir):** 20 logos de ~1000 px em até 10 s; desvio médio de borda < 0,5 px;
menos pontos que o Potrace com fidelidade igual ou melhor.

## Etapas do motor (uma imagem por núcleo)
1. `cores`: paleta das áreas chapadas; pixel de serrilhado só pode ser mistura das cores vizinhas.
2. `contorno`: regiões → arcos compartilhados entre vizinhos, com borda subpixel pela cobertura do serrilhado.
3. `ajuste`: cantos, depois programação dinâmica escolhe retas e cúbicas com o menor custo; círculo/elipse viram primitiva.
4. `montagem`: ordem de pintura; buraco opaco não é recortado; vizinhos ganham sangria sem ponto extra.
5. `juiz`: renderiza (resvg), mede desvio em px e localiza manchas de erro; refaz só os arcos ruins.
6. `relatorio`: página comparativa + `resultado.json`.

**Agente:** skill que roda o lote, olha só os reprovados e corrige com parâmetros ou edição do SVG,
sempre revalidando com `vetoriza julgar`.

**Fora da v1:** fotos, degradês reconstruídos, app web, plugin do Figma.
