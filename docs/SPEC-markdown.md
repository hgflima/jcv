# Spec: Renderização de Markdown em nós `text`

> **Status:** Implementado
> **Author:** Henrique Lima (assistido por Claude)
> **Date:** 2026-04-29
> **Parent spec:** [`SPEC.md`](./SPEC.md) — esta feature faz upgrade do nó `text` que hoje é exibido como texto plano para renderização markdown formatada.
> **Scope:** v0.x (incremental, não bloqueia release)

---

## 1. Objective

Renderizar o campo `text` dos nós `text` do JSON Canvas como **markdown formatado** dentro do box do nó, em vez do texto cru atual.

**Quem:** quem usa Obsidian Canvas (input principal do `jcv`). No Obsidian o `text` é editado como markdown e exibido formatado; no `jcv` v0 ele aparece como texto plano, o que faz checklists, headings e ênfase parecerem "quebrados".

**Sucesso = enquanto o `jcv` está aberto, dado um nó `text` cujo `text` contém markdown válido (CommonMark + alguns smart pieces de GFM):**

1. **Inline:** `**bold**`, `*italic*`, `` `code` ``, `~~strike~~` aparecem com o estilo correspondente do terminal.
2. **Links:** `[label](url)` mostra `label` como hyperlink OSC 8 (mesma convenção dos nós `link`); fallback para `label (url)` quando o terminal não suporta OSC 8 ou `NO_COLOR` está setado.
3. **Headings:** `# … ###### …` ficam em **bold** com cor de destaque; níveis 1-2 ganham underline; sem aumento de fonte (TTY não permite).
4. **Listas:** bulleted (`-`/`*`/`+`) e ordenadas (`1.`); aninhamento via indent visível; tasklists (`- [ ]` / `- [x]`) renderizam `☐` / `☑` (ASCII `[ ]` / `[x]` com `NO_COLOR` ou Unicode indisponível).
5. **Blockquote:** prefixo `│ ` na cor de destaque.
6. **Code block:** `` ``` `` renderiza com background diferenciado, sem highlighting de sintaxe.
7. **Horizontal rule:** linha de `─` da largura útil do box.
8. **Word-wrap:** todas as linhas quebram nas palavras dentro da largura útil do box (descontando bordas + padding).
9. **Truncamento:** quando a altura renderizada excede a altura do box, a última linha visível termina com `…` e o resto é descartado. Width do box continua sendo o do `.canvas` — não recalculamos geometria.
10. **`NO_COLOR`:** desativa cores e estilos com cor; mantém estrutura (bullets, prefixo `│`, headings em bold/underline ainda permitidos por serem atributos não-coloridos).
11. **Live reload:** edits no `.canvas` continuam disparando re-render dentro de ~500 ms; markdown inválido cai no banner de erro existente (mesmo path do parse error de hoje).

**Não-objetivos (v1 desta feature):**
- Tabelas GFM, footnotes, definition lists.
- Imagens (terminal não renderiza; ignoradas silenciosamente, alt-text como texto).
- HTML embutido (ignorado; tags removidas, conteúdo textual preservado).
- Syntax highlighting em code blocks.
- Editar o nó `text` no app (continua read-only).
- Aplicar markdown em nomes de nó `file`/`link`/`group` (escopo é só `text.text`).

---

## 2. Decisões de design e *trade-offs*

### 2.1 Parser: `pulldown-cmark`

Padrão de fato em Rust (mdbook, rustdoc), CommonMark estrito, parser por eventos (não constrói AST), fast e leve. Extensões opt-in: vamos habilitar `STRIKETHROUGH` e `TASKLISTS` (ambos GFM) por serem comuns em notas Obsidian. **Não** vamos habilitar `TABLES` no v1 — tabelas em box estreito de TTY são um problema de layout que prefiro adiar.

Alternativa avaliada: `comrak` (mais features mas binário maior; útil se quisermos GFM completo depois). Migração futura é viável já que ambos expõem eventos similares.

### 2.2 Não recalcular geometria do box

O `.canvas` define `width`/`height` explícitos por nó. Recalcular altura para caber o conteúdo renderizado quebraria o layout que o utilizador desenhou no Obsidian e poderia causar overlap entre nós (não temos resolver de colisão). Custo: textos longos truncam. Aceitável — Obsidian Canvas tem o mesmo comportamento na zoom-out (o utilizador redimensiona o box manualmente quando precisa).

### 2.3 Truncamento vertical com `…`

Mesma estratégia já usada para labels de edges (`src/render/edges.rs`). Mantém consistência visual e evita introduzir scroll por nó (que exigiria conceito de "nó focado" — fora do escopo do v0).

### 2.4 Sem syntax highlighting

Adicionar `syntect` ou similar dobra o tempo de build e o tamanho do binário. Code blocks ficam visíveis pelo background diferenciado; quem precisa de highlighting abre o arquivo no editor. Pode entrar num spec futuro.

### 2.5 Imagens e HTML são ignorados

Imagens: o protocolo Kitty/iTerm2 image existe mas é frágil entre terminais e fora de escopo do v0. Renderizar `alt` como texto preserva a informação semântica.
HTML: parser passa eventos `Html` que ignoramos (mantemos só o conteúdo textual de `Text` adjacentes). Evita trabalho de sanitização e renderização HTML.

### 2.6 OSC 8 para links inline (consistência com nós `link`)

Nós `link` já usam OSC 8 hoje (`README.md:71`). Reusar a mesma helper mantém comportamento previsível: clicável onde o terminal suporta, fallback `label (url)` onde não. Detecção de suporte segue o que já existe na codebase — não introduzimos detecção nova.

### 2.7 `NO_COLOR` preserva estrutura, não só remove cor

Espec do `NO_COLOR` (https://no-color.org) é ambígua sobre attrs como bold/underline. Vamos manter bold/underline/italic (são atributos, não cores) e desativar tudo que use `Color::*` — assim headings continuam distinguíveis em terminais monocromáticos sem violar a expectativa de "sem cor".

### 2.8 Caching do parse

Re-parse acontece em cada render frame seria caro. Vamos cachear o resultado do parse (`Vec<RenderLine>`) por nó, invalidado quando o `.canvas` é re-lido pelo watcher. Cache vive na struct do nó em memória, não persiste em disco.

---

## 3. Tech Stack

- **Parser:** `pulldown-cmark` (versão mais recente compatível com MSRV 1.75; provavelmente `0.12`).
- **Renderer:** ratatui `Line`/`Span` (já em uso). Sem dep nova além do parser.
- **Wrap:** começar com `textwrap` se a função existente do ratatui não bastar; manter como segunda dep só se necessário.

---

## 4. Commands

```
Build:    cargo build
Test:     cargo test
Lint:     cargo clippy --all-targets -- -D warnings
Fmt:      cargo fmt
Run dev:  cargo run -- tests/fixtures/all-node-types.canvas
Snap:     cargo insta review
```

---

## 5. Project Structure

```
src/render/
  markdown.rs   ← NOVO: parse → Vec<Line<'static>>; helpers de wrap/truncate
  nodes.rs      ← chama markdown::render() para nós `text` (substitui o path atual de plain text)
  theme.rs      ← novas entradas: heading_color, code_bg, blockquote_color, link_color (já pode existir)
tests/fixtures/
  markdown-basics.canvas   ← NOVO: fixture com um nó text exercitando cada feature
docs/
  SPEC-markdown.md         ← este arquivo
```

---

## 6. Code Style

Seguir o que já existe em `src/render/nodes.rs` (snake_case, funções pequenas, sem `unwrap()` em paths não-test). Exemplo do shape esperado:

```rust
// src/render/markdown.rs
pub(crate) fn render(text: &str, width: u16, theme: &Theme, no_color: bool) -> Vec<Line<'static>> {
    let mut opts = pulldown_cmark::Options::empty();
    opts.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    opts.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
    let parser = pulldown_cmark::Parser::new_ext(text, opts);
    // … walk events, build Vec<Line>, wrap ao fim
}
```

---

## 7. Testing Strategy

- **Unit tests** em `src/render/markdown.rs`: tabela de inputs (string md → `Vec<Line>` esperado) cobrindo cada feature do §1. Foco em estrutura (número de linhas, spans, estilos), não em bytes exatos do terminal.
- **Snapshot tests** com `insta` (já no `dev-dependencies`): renderizar `tests/fixtures/markdown-basics.canvas` e comparar com snapshot textual. Atualizar via `cargo insta review`.
- **Regressão de plain text:** garantir que nó `text` sem nenhum markdown renderiza idêntico ao comportamento atual (texto cru, com word-wrap).
- **`NO_COLOR`:** snapshot dedicado com a env var setada para travar o degradê.

---

## 8. Boundaries

- **Always:**
  - Manter `cargo test` e `cargo clippy --all-targets -- -D warnings` verdes antes de cada commit.
  - Atualizar a seção "Supported nodes" do README quando o comportamento do nó `text` mudar.
  - Snapshots novos passam por `cargo insta review` (humano valida).
- **Ask first:**
  - Adicionar features além das listadas no §1 (tabelas, footnotes, syntax highlight, imagens).
  - Mudar o comportamento de truncamento (ex: scroll por nó).
  - Adicionar dep nova além de `pulldown-cmark`.
- **Never:**
  - Modificar arquivos `.canvas` no disco (read-only é invariante do produto).
  - Recalcular `width`/`height` dos nós a partir do conteúdo.
  - Renderizar HTML cru (mesmo `<br>`).

---

## 9. Success Criteria

A feature está pronta quando:

- [ ] Nó `text` com `**bold**`, `*italic*`, `` `code` ``, `~~strike~~`, `[link](url)` mostra os estilos esperados em Warp e iTerm2.
- [ ] Headings 1-6 renderizam com bold + cor; H1/H2 ganham underline.
- [ ] Listas bulleted, ordenadas e tasklists renderizam com marcadores corretos e indent.
- [ ] Blockquote prefixa `│ ` em todas as linhas do bloco.
- [ ] Code block tem background distinto e preserva indentação interna.
- [ ] Conteúdo que excede a altura do box trunca com `…` na última linha visível.
- [ ] `NO_COLOR=1` remove cor mas mantém bold/underline/italic e estrutura.
- [ ] Snapshot test em `tests/fixtures/markdown-basics.canvas` aprovado.
- [ ] README seção "Supported nodes" atualizada para refletir markdown rendering.
- [ ] `cargo test` e `cargo clippy --all-targets -- -D warnings` verdes.
- [ ] Live-reload continua funcionando: editar markdown no `.canvas` re-renderiza em <500 ms.

---

## 10. Open Questions

1. **Theme tokens:** os campos novos (`heading_color`, `code_bg`, `blockquote_color`, `link_color`) já existem no `theme.rs` ou precisamos adicioná-los? Decidir na fase Plan ao ler o arquivo.
2. **Largura útil:** `width - 2` (bordas) é suficiente ou já existe constante de padding em `nodes.rs`? Verificar na fase Plan.
3. **Wrap de strings com SGR escapes:** word-wrap após aplicar estilos pode quebrar sequences. Decisão provisória: wrap *antes* de transformar em `Span`s, depois aplica estilo span-a-span. Validar quando implementar.
