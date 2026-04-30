# Implementation Plan: Markdown rendering em nós `text`

> **Spec:** [`SPEC-markdown.md`](./SPEC-markdown.md) · **Parent plan:** [`PLAN.md`](./PLAN.md)
> **Status:** Draft · **Date:** 2026-04-29

## Overview

Substituir o render de texto plano dos nós `text` por markdown formatado (CommonMark + strikethrough + tasklists), preservando word-wrap e truncamento dentro do box. Slicing vertical: cada slice deixa `cargo run -- tests/fixtures/markdown-basics.canvas` exibindo mais features sem regredir as anteriores.

## Architecture Decisions

- **`pulldown-cmark` event-based parser** (SPEC §2.1). Sem AST; iteramos sobre `Event` e construímos `Vec<Line<'static>>` directamente — barato e leve.
- **Cache do parse na struct do nó em memória** (SPEC §2.8). Invalidação no path do watcher (já recria `Canvas`, logo a struct é nova). v1 não precisa de invalidação fina.
- **Wrap antes de aplicar SGR** (SPEC §10 Q3): segmentar por palavras dentro de cada `Line` em texto plano, depois transformar segmentos em `Span`s estilados. Evita partir sequências.
- **Sem geometria nova:** largura útil = `area.width.saturating_sub(2)` (bordas), altura útil = `area.height.saturating_sub(2)`. Truncar com `…` na última linha visível.
- **OSC 8 só onde já existe support helper.** Se não houver helper hoje (ver §Risks), a spec assume errado — então o link vira `label (url)` em fallback ASCII. Decidir antes de Phase 2.
- **Tokens de tema novos** centralizados em `theme.rs` (`heading`, `code_fg`, `code_bg`, `blockquote`, `link`, `strikethrough`).
- **Sem TaskList GFM completo:** só `[ ]`/`[x]` parseados via `Options::ENABLE_TASKLISTS`.

## Task List

### Phase 1: Foundation

- [x] **Task 1: Adicionar dep + skeleton de `render/markdown.rs`**
  - **Descrição:** Adicionar `pulldown-cmark` ao `Cargo.toml`. Criar `src/render/markdown.rs` com função pública `render(text: &str, width: u16, height: u16, theme: &Theme) -> Vec<Line<'static>>` que **só** parseia e devolve cada `Event::Text` como uma `Line` de texto plano (sem estilo). Registar o módulo em `render/mod.rs`. Não tocar ainda em `nodes.rs`.
  - **Acceptance:**
    - [ ] `cargo build` verde com a nova dep
    - [ ] Unit test: `render("hello", 80, 10, &theme)` devolve 1 `Line` com `"hello"`
    - [ ] Unit test: `render("a\n\nb", ...)` devolve 2 `Line`s (CommonMark colapsa newline single em espaço; double = parágrafo)
    - [ ] Spans devolvidos são `'static` (sem borrows do input)
  - **Verification:** `cargo test markdown::tests` + `cargo clippy --all-targets -- -D warnings`
  - **Dependencies:** None
  - **Files:** `Cargo.toml`, `src/render/markdown.rs`, `src/render/mod.rs`
  - **Scope:** S

- [x] **Task 2: Tokens de tema para markdown**
  - **Descrição:** Adicionar campos `heading`, `code_fg`, `code_bg`, `blockquote`, `link`, `strikethrough` ao `Theme`. Defaults sensíveis (heading = `Cyan`, blockquote = `DarkGray`, link = `Blue`, code_fg = `LightYellow`, code_bg = `Color::Rgb(40,40,40)`, strikethrough = `Color::Reset`). `NO_COLOR` continua a forçar `Color::Reset` via `style()`.
  - **Acceptance:**
    - [ ] `Theme::with_colors(true)` expõe os 6 tokens novos com valores != Reset
    - [ ] `Theme::with_colors(false).style(theme.heading)` devolve `Style::default()` (sem cor)
    - [ ] Testes existentes em `theme.rs` continuam verdes
  - **Verification:** `cargo test theme::`
  - **Dependencies:** None (paraleliza com Task 1)
  - **Files:** `src/render/theme.rs`
  - **Scope:** XS

### Checkpoint A: Foundation
- [ ] `cargo test` + `cargo clippy --all-targets -- -D warnings` verdes
- [ ] Path do parser existe e devolve `Vec<Line>` válido para texto plano

### Phase 2: Inline rendering (vertical slice 1)

- [x] **Task 3: Inline styles — bold, italic, code, strikethrough**
  - **Descrição:** Em `markdown::render`, tratar eventos `Start(Strong/Emphasis/Strikethrough)` e `Code(_)` empilhando `Style` numa stack durante o walk. Emitir `Span` estilado por cada `Event::Text`. Activar `Options::ENABLE_STRIKETHROUGH`. Inline code aplica `theme.code_fg` + `bg(theme.code_bg)`.
  - **Acceptance:**
    - [ ] `**bold**` produz `Span` com `Modifier::BOLD`
    - [ ] `*italic*` produz `Span` com `Modifier::ITALIC`
    - [ ] `` `code` `` produz `Span` com `fg=code_fg, bg=code_bg`
    - [ ] `~~x~~` produz `Span` com `Modifier::CROSSED_OUT`
    - [ ] Combinação `**bold *italic***` mantém ambos os modifiers no nested span
    - [ ] `NO_COLOR=1`: bold/italic/strike preservados (são Modifier, não Color); code perde fg/bg
  - **Verification:** `cargo test markdown::tests::inline_`
  - **Dependencies:** Task 1, Task 2
  - **Files:** `src/render/markdown.rs`
  - **Scope:** M

- [x] **Task 4: Inline links com fallback `label (url)`**
  - **Descrição:** Tratar `Start(Link { dest_url, .. })` e `End(Link)`. Decisão tomada com base no §Risks: se não existe helper OSC 8 em uso (ver Open Question 1), emitir sempre `label (url)` com `label` em `theme.link` + `Modifier::UNDERLINED`. Caso contrário, reusar a helper.
  - **Acceptance:**
    - [ ] `[label](https://x)` → spans `[label, " (https://x)"]` (ou OSC 8 se helper existir)
    - [ ] `label` carrega `fg=theme.link` + UNDERLINED
    - [ ] `NO_COLOR=1`: cor cai, UNDERLINED preserva-se
    - [ ] URL com caracteres especiais (`?`, `&`, `#`) não é truncada
  - **Verification:** `cargo test markdown::tests::link_`
  - **Dependencies:** Task 3 (stack de estilos)
  - **Files:** `src/render/markdown.rs`
  - **Scope:** S

- [x] **Task 5: Wrap por palavra + truncate vertical**
  - **Descrição:** Após gerar todas as `Line`s, aplicar word-wrap à largura útil (`width-2`). Cada `Line` que excede é partida em múltiplas, preservando os `Span`s/estilos (segmentar pelo conteúdo dos spans, não por bytes do output). Se `lines.len() > height-2`, truncar e substituir o último char visível da última linha por `…`.
  - **Acceptance:**
    - [ ] `render("a b c d e", width=5, height=10, ...)` produz ≥2 linhas (5 cells úteis = 3 cols)
    - [ ] Quebra ocorre em fronteira de palavra (não no meio de "bold")
    - [ ] Estilo de span continua correcto após wrap (bold mantém em ambas as linhas se a palavra original era bold)
    - [ ] Conteúdo que excede altura → última linha visível termina em `…`
    - [ ] Palavra única > largura: hard-break com `…` no fim do segmento
  - **Verification:** `cargo test markdown::tests::wrap_`
  - **Dependencies:** Task 3
  - **Files:** `src/render/markdown.rs`
  - **Scope:** M

- [x] **Task 6: Wire-up em `nodes.rs::draw_text`**
  - **Descrição:** Substituir `Paragraph::new(n.text.as_str()).wrap(...)` por `Paragraph::new(markdown::render(...))` passando `area.width`, `area.height`, `theme`. Manter o block/borders existentes. Remover `Wrap { trim: false }` (wrap é nosso agora).
  - **Acceptance:**
    - [ ] `cargo run -- tests/fixtures/single-text.canvas` continua a mostrar o texto (regressão zero)
    - [ ] Snapshot test existente em `nodes::tests` aprova após `cargo insta review` (ou continua igual se o texto da fixture for plano)
    - [ ] Novo unit test: nó com `text: "**hi**"` produz cell em (1,1) com BOLD
  - **Verification:** `cargo test render::` + manual: abrir `single-text.canvas`
  - **Dependencies:** Task 3, Task 4, Task 5
  - **Files:** `src/render/nodes.rs`
  - **Scope:** S

### Checkpoint B: Inline funciona end-to-end
- [ ] Demo: nó `text` com `**bold**` `*italic*` `` `code` `` `~~strike~~` `[link](url)` exibe correctamente
- [ ] Plain-text continua idêntico ao v0
- [ ] `NO_COLOR=1` preserva attrs e remove cores

### Phase 3: Block rendering (vertical slice 2)

- [x] **Task 7: Headings (1-6)**
  - **Descrição:** `Start(Heading { level, .. })` empurra estilo `bold + fg=theme.heading`; H1/H2 adicionam `UNDERLINED`. Não alterar geometria.
  - **Acceptance:**
    - [ ] `# H1` → Line com bold + heading color + UNDERLINED
    - [ ] `### H3` → bold + heading, sem underline
    - [ ] Heading vazio (`#`) não panica
  - **Verification:** `cargo test markdown::tests::heading_`
  - **Dependencies:** Task 6
  - **Files:** `src/render/markdown.rs`
  - **Scope:** S

- [x] **Task 8: Listas (bulleted + ordered + tasklists)**
  - **Descrição:** `Start(List(None))` = bulleted, `Start(List(Some(n)))` = ordered começando em `n`. Cada `Item` emite uma Line prefixada: `"- "` (bulleted), `"N. "` (ordered, contador local). Indent de 2 spaces por nível de aninhamento. Tasklists: `Event::TaskListMarker(true)` → `"☑ "`, `false` → `"☐ "` (ASCII `[x]`/`[ ]` se `NO_COLOR` OU se Unicode indisponível — usar `NO_COLOR` como proxy v1; melhorias adiadas).
  - **Acceptance:**
    - [ ] `- a\n- b` → 2 lines `"- a"`, `"- b"`
    - [ ] `1. a\n2. b` → `"1. a"`, `"2. b"`
    - [ ] `- [x] done\n- [ ] todo` → `"☑ done"`, `"☐ todo"` (com cor) e `"[x] done"`, `"[ ] todo"` em `NO_COLOR`
    - [ ] Lista aninhada: `- a\n  - b` → `"- a"`, `"  - b"` (indent preservado)
  - **Verification:** `cargo test markdown::tests::list_`
  - **Dependencies:** Task 7
  - **Files:** `src/render/markdown.rs`
  - **Scope:** M

- [x] **Task 9: Blockquote**
  - **Descrição:** `Start(BlockQuote)` activa flag; cada Line emitida dentro recebe prefixo `"│ "` em `theme.blockquote` color. Aninhamento empurra prefixos extra.
  - **Acceptance:**
    - [ ] `> hello` → Line `"│ hello"` com prefixo em blockquote color
    - [ ] `> > nested` → Line `"│ │ nested"`
    - [ ] Prefixo mantém-se em todas as linhas após wrap
  - **Verification:** `cargo test markdown::tests::blockquote_`
  - **Dependencies:** Task 8
  - **Files:** `src/render/markdown.rs`
  - **Scope:** S

- [x] **Task 10: Code block + horizontal rule**
  - **Descrição:** `Start(CodeBlock(_))`: cada Line interna recebe `bg=theme.code_bg` em toda a largura útil + `fg=theme.code_fg`, sem highlighting. `Event::Rule` → Line preenchida com `─` na largura útil (em `theme.border`).
  - **Acceptance:**
    - [ ] ` ```\nfn main(){}\n``` ` → Line com bg distinto, conteúdo preservado, indent interna preservada
    - [ ] `---` → Line de `─` width-aware
    - [ ] Code block multi-linha mantém bg em todas as linhas (não só a primeira)
  - **Verification:** `cargo test markdown::tests::code_block_` + `cargo test markdown::tests::rule_`
  - **Dependencies:** Task 9
  - **Files:** `src/render/markdown.rs`
  - **Scope:** M

### Checkpoint C: Block features completas
- [ ] Todas as features do SPEC §1 (1-7) implementadas
- [ ] `cargo test render::` verde

### Phase 4: Polish, fixture, ship

- [ ] **Task 11: Fixture `markdown-basics.canvas` + snapshot test**
  - **Descrição:** Criar `tests/fixtures/markdown-basics.canvas` com 1 nó `text` que exercita cada feature do SPEC §1 (inline, headings, listas, tasklists, blockquote, code block, hr, link). Adicionar snapshot test em `tests/render_snapshot_test.rs` (criar se não existir) que renderiza para `Buffer` 80×30 e compara via `insta::assert_snapshot!`. `cargo insta review` para aprovar primeira run.
  - **Acceptance:**
    - [ ] Fixture parseia sem erro (`cargo run -- tests/fixtures/markdown-basics.canvas` abre)
    - [ ] Snapshot capturado e revisto manualmente
    - [ ] Re-run sem mudanças não invalida snapshot
  - **Verification:** `cargo insta test --review` (revisão humana)
  - **Dependencies:** Task 10
  - **Files:** `tests/fixtures/markdown-basics.canvas`, `tests/render_snapshot_test.rs`, `src/render/snapshots/*.snap`
  - **Scope:** S

- [ ] **Task 12: Snapshot dedicado para `NO_COLOR`**
  - **Descrição:** Adicionar segundo snapshot test que render iza a mesma fixture com um `Theme::with_colors(false)` e captura o degradê. Nome do snapshot: `markdown_basics_no_color`.
  - **Acceptance:**
    - [ ] Snapshot mostra estrutura preservada (bullets, prefixo `│`, headings) sem cor
    - [ ] Modifiers (bold/italic/underline) ainda visíveis no buffer (validar via `assert_eq!` no Style de cells específicas, não só no texto)
  - **Verification:** `cargo insta test --review`
  - **Dependencies:** Task 11
  - **Files:** `tests/render_snapshot_test.rs`, `src/render/snapshots/`
  - **Scope:** XS

- [ ] **Task 13: Regressão de plain-text + perf check**
  - **Descrição:** Adicionar test que renderiza `tests/fixtures/single-text.canvas` (texto plano) e verifica byte-equivalence (ou cell-equivalence) com o output v0. Rodar `tests/perf_test.rs` no release mode para confirmar que o markdown path não regrediu o alvo de <100ms para 100 nodes.
  - **Acceptance:**
    - [ ] Plain text fixture continua a render izar com mesmo output
    - [ ] `cargo test --release perf_test` passa
    - [ ] Cache do parse não cresce indefinidamente (lifetime amarrada à struct do nó)
  - **Verification:** `cargo test --release`
  - **Dependencies:** Task 11
  - **Files:** `tests/render_snapshot_test.rs` (ou `tests/parse_test.rs`)
  - **Scope:** XS

- [ ] **Task 14: Atualizar README "Supported nodes"**
  - **Descrição:** Atualizar a secção do README que descreve o nó `text` para mencionar markdown rendering com a lista de features suportadas e as não-objetivos (sem tabelas/imagens/HTML/syntax highlight). Atualizar `docs/SPEC-markdown.md` Status para "Implementado".
  - **Acceptance:**
    - [ ] README descreve o que markdown render iza
    - [ ] README cita `NO_COLOR` behavior
    - [ ] SPEC status atualizado
  - **Verification:** `cargo run -- tests/fixtures/markdown-basics.canvas` confere visualmente o claim
  - **Dependencies:** Task 13
  - **Files:** `README.md`, `docs/SPEC-markdown.md`
  - **Scope:** XS

### Checkpoint D: Feature shipped
- [ ] SPEC §9 todos os bullets ✓
- [ ] `cargo test` + `cargo clippy --all-targets -- -D warnings` verdes
- [ ] Live-reload em fixture markdown re-render iza em <500 ms (manual)
- [ ] README atualizado

## Risks and Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| SPEC §2.6 afirma "Nós `link` já usam OSC 8 hoje" mas `rg` não encontra OSC 8 em `src/` | Med | Open Question 1 abaixo; Task 4 assume fallback `label (url)` por defeito até confirmação |
| Word-wrap span-aware é mais subtil do que parece (multi-byte chars, combinação de modifiers) | Med | Task 5 isolada; testar UTF-8 + emoji nas acceptance criteria; usar `unicode-width` se a aritmética com `chars().count()` não bastar (dep nova → "Ask first" pela SPEC §8) |
| `pulldown-cmark` versão recente pode requerer MSRV >1.75 | Low | Pinar versão `0.12` no Task 1; se falhar, downgrade para `0.10` |
| Cache do parse: invalidar errado → texto stale após edição | Med | Confiar no path do watcher (recria `Canvas` inteiro); não cachear entre invocações de `render` no mesmo Canvas — cache vive em `Vec<Line>` campo opcional do `TextNode` em runtime, povoado lazy |
| Snapshot tests frágeis a width/height defaults | Med | Fixar dimensões do snapshot test em 80×30 explicitamente; documentar no test |

## Open Questions

1. **OSC 8 em links: existe helper hoje?** `rg "OSC 8|\\x1b\\]8|hyperlink"` em `src/` devolve 0 matches. SPEC §2.6 está desactualizada ou a feature foi removida. **Decisão proposta:** Task 4 implementa só fallback `label (url)`; se o utilizador confirmar que quer OSC 8, abre-se task adicional pós-Task 14.
2. **Tasklist marker em `NO_COLOR`:** o spec diz "ASCII `[ ]` / `[x]` com `NO_COLOR` ou Unicode indisponível". Detectar Unicode disponibility é frágil em TTY; v1 usa `NO_COLOR` como proxy único. Confirmar antes de Task 8.
3. **Wrap library:** SPEC §3 menciona `textwrap` como possível segunda dep. **Decisão proposta:** começar sem ela (Task 5 implementa wrap próprio span-aware); só adicionar se aparecerem bugs Unicode reais.

## Parallelization Notes

- Task 1 e Task 2 são independentes — paralelizáveis.
- Tasks 3-5 têm dependência sequencial; Task 4 pode arrancar logo após Task 3 (não precisa de Task 5).
- Tasks 7-10 (block features) são independentes entre si após Task 6, mas a ordem proposta dá um produto utilizável a cada checkpoint.
- Tasks 11-14 são polish — ordem flexível, mas Task 14 (README) deve ser última.

## Verification (gating para sair desta fase)

- [x] Cada task tem acceptance criteria testáveis
- [x] Cada task tem step de verificação
- [x] Dependências identificadas e ordenadas
- [x] Nenhuma task toca >5 ficheiros (max é Task 11 com 3)
- [x] Checkpoints entre fases
- [ ] Humano (Henrique) reviu e aprovou
