# Spec amendment: Ctrl+scroll para pan horizontal (substitui Shift)

> **Status:** Draft (aguarda aprovação)
> **Date:** 2026-04-29
> **Parent:** [`SPEC-mouse-scroll.md`](./SPEC-mouse-scroll.md)
> **Replaces:** §3 "Mapeamento final" (linhas Shift+scroll) e §2.6 (nota de seleção continua)
> **Triggered by:** Verificação manual em Warp e iTerm2 mostrou que `Shift+scroll` não chega ao app — engolido pelo terminal. Pesquisa salva em `artifacts/research/2026-04-29-modifier-scroll-terminals-technical.md`.

---

## 1. Objective

Tornar o pan horizontal via mouse funcional **out-of-the-box** em iTerm2, Ghostty, Alacritty, WezTerm, kitty e Terminal.app, trocando o modificador de `Shift` para `Ctrl`. Manter `Alt+scroll` para zoom. Documentar limitação do Warp (não propaga modificador algum).

**Sucesso:** após esta mudança, em iTerm2 padrão (sem config extra), o usuário consegue:
- Scroll puro → pan vertical (já funciona)
- `Ctrl + scroll` → pan horizontal (novo, substitui Shift)
- `Alt + scroll` → zoom (já funciona)

E em Warp, o usuário entende que **mouse só faz pan vertical** e que zoom/horizontal precisa do teclado.

---

## 2. Decisão de design

### 2.1 Por que `Ctrl` e não `Shift`

Pesquisa empírica + reference matrix em `artifacts/research/2026-04-29-modifier-scroll-terminals-technical.md`:

- iTerm2 hard-coded engole `Shift+wheel` (selection / scrollback) — **não desabilitável**.
- Alacritty hard-coded engole também.
- Ghostty/WezTerm/kitty engolem por padrão, configurável só com setting opt-in.
- Warp não envia bit nenhum.
- `Ctrl+wheel` passa em **todos** os terminais que propagam modificadores.

`Ctrl` é o único modificador deliverable de forma confiável sem exigir config do usuário. A spec original já reservou `Ctrl+scroll` (§3, "fica livre/reservado") justamente para esta possibilidade.

### 2.2 Por que aceitar a perda de paridade Figma/Miro

Figma usa `Shift+wheel` para horizontal. Manter paridade exigiria que o usuário configure cada terminal (e nem ajuda no Warp). Custo de aprender `Ctrl+wheel` no `jcv` (uma convenção) é menor que custo de cada usuário descobrir e ajustar a config do seu terminal.

### 2.3 Warp não é resolvido neste amendment

Warp tem limitação upstream (issues #1114, #4593) — nenhum modificador chega. Documentamos no README. Usuário usa teclado (`h`/`l` para horizontal, `+`/`-` para zoom).

### 2.4 Remover tracing::debug diagnóstico

O `tracing::debug` adicionado em `src/app.rs:149-153` durante diagnóstico não pertence à feature. Removido neste amendment.

---

## 3. Mapeamento final (substitui §3 do parent)

| Input | Action | Equivalente teclado |
|---|---|---|
| `ScrollUp` | `Pan { dx: 0, dy: -MOUSE_PAN_STEP }` | `↑` / `k` |
| `ScrollDown` | `Pan { dx: 0, dy: MOUSE_PAN_STEP }` | `↓` / `j` |
| `ScrollLeft` | `Pan { dx: -MOUSE_PAN_STEP, dy: 0 }` | `←` / `h` |
| `ScrollRight` | `Pan { dx: MOUSE_PAN_STEP, dy: 0 }` | `→` / `l` |
| **`Ctrl + ScrollUp`** | `Pan { dx: -MOUSE_PAN_STEP, dy: 0 }` | `←` / `h` |
| **`Ctrl + ScrollDown`** | `Pan { dx: MOUSE_PAN_STEP, dy: 0 }` | `→` / `l` |
| `Alt + ScrollUp` | `Zoom { factor: MOUSE_ZOOM_FACTOR }` | `+` |
| `Alt + ScrollDown` | `Zoom { factor: 1.0 / MOUSE_ZOOM_FACTOR }` | `-` |
| `Shift + scroll` | **livre / não mapeado** (terminal pode usar para scrollback) | — |

Precedência: `Alt` vence `Ctrl` (zoom é o uso explícito de modifier).

---

## 4. Tech & implementação

Mudanças mínimas. Sem novas dependências.

1. **`src/input.rs`** —
   - Trocar `let shift = event.modifiers.contains(KeyModifiers::SHIFT);` por `let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);`
   - Trocar os dois ramos `if shift` por `if ctrl` no match.
   - Atualizar 4 testes: `shift_scroll_*_pans_*` → `ctrl_scroll_*_pans_*`; `alt_takes_precedence_over_shift` → `alt_takes_precedence_over_ctrl`.
2. **`src/app.rs`** — remover bloco `tracing::debug!(...)` adicionado para diagnóstico.
3. **`src/main.rs`** — `KEYMAP_HELP`: `"Shift = horizontal"` → `"Ctrl = horizontal"`.
4. **`README.md`** — tabela de mouse atualizada + nota sobre Warp.
5. **`docs/SPEC-mouse-scroll.md`** — anotação de "superseded by amendment 2026-04-29" no §3 e §2.6 referenciando este amendment.

Sem mudanças em `canvas/`, `layout/`, `render/`, `watcher.rs`, `Cargo.toml`.

---

## 5. Code style

Sem mudança de estilo. Função pura `dispatch_mouse` mantém o mesmo contrato. Os testes seguem o pattern existente:

```rust
#[test]
fn ctrl_scroll_up_pans_left() {
    assert_eq!(
        dispatch_mouse(m(MouseEventKind::ScrollUp, KeyModifiers::CONTROL), false),
        Action::Pan { dx: -MOUSE_PAN_STEP, dy: 0 }
    );
}
```

---

## 6. Testing strategy

- **Unit tests:** atualizar 4 testes existentes (Shift→Ctrl). Cobertura igual.
- **Verificação manual:** `tests/fixtures/all-node-types.canvas` em iTerm2 (alvo principal deste amendment) — verificar que `Ctrl+scroll` faz pan horizontal idêntico a `h`/`l`.
- **No-regression:** todos os atalhos de teclado e scroll puro continuam idênticos.

---

## 7. Boundaries

**Always do:**
- Manter `dispatch_mouse` puro e testável.
- Atualizar parent spec (`SPEC-mouse-scroll.md`) com pointer pra cá.

**Ask first:**
- Adicionar `Shift` como **alias** (Approach 3 da pesquisa).
- Investir tempo em workaround para Warp (não há).

**Never do:**
- Manter ambos modificadores (Shift + Ctrl) sem decisão explícita.
- Quebrar atalhos de teclado.

---

## 8. Success criteria

- [ ] Em iTerm2 padrão, `Ctrl+scroll` faz pan horizontal idêntico a setas `←`/`→`.
- [ ] `Alt+scroll` continua fazendo zoom (sem regressão).
- [ ] Scroll puro continua fazendo pan vertical (sem regressão).
- [ ] Em Warp, scroll puro funciona; `Ctrl+scroll` e `Alt+scroll` provavelmente não funcionarão (limitação documentada, esperado).
- [ ] `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` verde.
- [ ] `--help`, README e `SPEC-mouse-scroll.md` atualizados e consistentes.
- [ ] `tracing::debug` de diagnóstico removido de `src/app.rs`.

---

## 9. Open questions

Nenhuma. Pesquisa em `artifacts/research/2026-04-29-modifier-scroll-terminals-technical.md` decidiu o trade-off.

---

## 10. Verification

- [x] Cobre as 6 áreas core (objective, tech, commands [implícito no parent], structure [n/a, sem novos arquivos], style, testing, boundaries)
- [ ] Henrique reviu e aprovou
- [x] Success criteria específicos e testáveis
- [x] Boundaries definidas
- [x] Spec guardada no repo
