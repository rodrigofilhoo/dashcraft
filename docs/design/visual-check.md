# Procedimento de captura e comparação visual (`macOS` e `Windows`)

Este documento descreve como gerar as capturas `before` (antes da Fase 1) e `after` (Fase 6) para todas as telas de [screens.md](screens.md).

## 1. Preparação comum

1. Utilize **exclusivamente** o projeto sintético de exemplo:
   - Arquivo: `reference/examples/acme-outfitters/AcmeOutfitters.pbip`
   - Blob map: `reference/examples/acme-outfitters/blob-map.json`
2. Destino das imagens (sempre sob `target/`, já ignorado pelo Git):
   - Antes: `target/tmp/design/before/<Sxx>.png`
   - Depois: `target/tmp/design/after/<tema>/<Sxx>.png` (`light`, `dark`, `high`)

## 2. Procedimento manual no macOS

A automação CDP (`scripts/app-checks/visual.mjs`) usa WebView2 e roda apenas no Windows. No macOS:

1. Inicie o app em modo dev com o exemplo Acme Outfitters:
   ```sh
   DASHCRAFT_BLOB_MAP=reference/examples/acme-outfitters/blob-map.json \
     npx --prefix app tauri dev -- reference/examples/acme-outfitters/AcmeOutfitters.pbip
   ```
   *(Alternativa com binário já compilado: passe o caminho de `AcmeOutfitters.pbip` após `--`.)*
2. Ajuste a janela para exatamente **1440×900** em escala **100%** (sem zoom do SO/WebView).
   Você pode conferir via DevTools (ou redimensionar via AppleScript / tamanho da janela principal).
3. Siga os passos da tabela em [screens.md](screens.md) para cada estado `S01`–`S21`.
4. Capture a janela com o atalho nativo do macOS:
   - `Cmd + Shift + 4`, depois `Barra de Espaço`, clique na janela do DashCraft (ou `screencapture -l <window_id> target/tmp/design/before/S02.png` para evitar sombra/borda variável, usando `-o` se desejar sem sombra).
5. Salve cada arquivo como `target/tmp/design/before/S01.png` … `S21.png`.

> **Importante:** as capturas `before` devem ser tiradas **antes** da Fase 1 (Lote 1.2), enquanto a interface ainda está no visual original.

## 3. Procedimento automatizado no Windows

Com o binário de debug compilado (`(cd app && npx tauri build --debug --no-bundle)`):

```sh
node scripts/app-checks/visual.mjs before
```

E na Fase 6:

```sh
node scripts/app-checks/visual.mjs after
node scripts/app-checks/visual.mjs after --theme dark
node scripts/app-checks/visual.mjs after --theme high
```

## 4. Critérios de comparação (Fase 6)

Ao comparar `before/*.png` contra `after/*.png` e contra `target/tmp/design/craft-gallery/*.png`:

1. **Layout preservado:** posições e proporções de TitleBar, Ribbon, ViewRail, painéis laterais, barra de fórmulas, PageTabs e StatusBar permanecem equivalentes ao Power BI Desktop.
2. **Conteúdo do relatório inalterado:** em `S02` e `S03`, a página do relatório, gráficos e controles HTML de slicer/apply/eraser devem permanecer visualmente idênticos entre `before` e `after`.
3. **Conformidade Craft:** alturas de controle, raios, espaçamentos, ícones e estados (`hover`, `pressed`, `focus-visible`, `disabled`) devem corresponder ao gabarito em `target/tmp/design/craft-gallery/`.
4. **Temas e contraste:** em `after` (`light`, `dark`, `high`), nenhum texto pode perder legibilidade ou vazar fundo claro/escuro incorreto.
