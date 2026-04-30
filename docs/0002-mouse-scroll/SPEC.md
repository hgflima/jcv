# Spec: Mouse scroll para pan e zoom

> **Status:** Implementado, com amendment 2026-04-29
> **Author:** Henrique Lima (assistido por Claude)
> **Date:** 2026-04-29
> **Parent spec:** [`SPEC.md`](./SPEC.md) — esta feature reabre a Open Question §11 ("Mouse support") e resolve-a para `pan` + `zoom` via scroll.
> **Scope:** v0.x (incremental, não bloqueia release)
>
> **⚠️ Amendment:** [`SPEC-mouse-scroll-amendment.md`](./SPEC-mouse-scroll-amendment.md)
> substitui §3 e §2.6 — `Shift+scroll` foi trocado por `Ctrl+scroll` para pan
> horizontal, porque iTerm2 e Alacritty engolem `Shift+wheel` em hardware.
> Warp não propaga modificadores de mouse (limitação documentada).

---

## 1. Objective

Permitir navegar e dar zoom no canvas usando a roda do mouse, mantendo todos os atalhos de teclado existentes intactos.

**Quem:** o autor (canhoto, mouse na esquerda) e qualquer utilizador que prefira mouse a `hjkl`/setas/`+`/`-` para sessões longas de inspecção visual.

**Sucesso = enquanto o `jcv` está aberto, o utilizador consegue:**
1. Rolar a roda do mouse → canvas faz pan vertical (equivalente a `↑/↓`).
2. `Shift` + roda → canvas faz pan horizontal (equivalente a `←/→`).
3. `Alt` + roda → canvas dá zoom in/out (equivalente a `+`/`-`). O utilizador pressiona fisicamente o `⌥` direito do teclado por ergonomia (canhoto), mas o app aceita qualquer Alt.

---

## 2. Decisões de design e *trade-offs*

### 2.1 Por que `Alt` e não `Cmd` para zoom

Pedido original era `Cmd + scroll` para zoom. **Cmd não chega ao TUI**: emuladores de terminal no macOS interceptam Cmd antes de o evento ser repassado ao programa. Crossterm só recebe `Shift`, `Ctrl`, `Alt` em `MouseEvent.modifiers`; não existe `KeyModifiers::SUPER/META` confiável a partir do terminal.

Solução: usar `Alt`. Vantagens:
- Funciona em todos os terminais e em Linux (Cmd nem existe lá).
- Fica simétrico com `Shift + scroll` (ambos modifiers padrão de mouse).
- Permite usar fisicamente o `⌥` direito (ergonomia para canhoto).

### 2.2 Por que não distinguir Alt esquerdo de Alt direito

O protocolo de mouse do terminal (SGR/X10) carrega apenas bits para Shift/Ctrl/Alt — não diz qual lado. Crossterm vê `KeyModifiers::ALT`. Não é possível restringir ao Alt direito **e também não é necessário**: o utilizador pressiona o `⌥` direito por preferência física; o app só vê "Alt está pressionado".

### 2.3 Scroll puro = pan vertical (não zoom)

Decisão alinhada com convenção da maioria das ferramentas (Figma, Miro, Excalidraw, Obsidian Canvas no desktop). Zoom requer modifier explícito (`Alt`).

### 2.4 Terminal alvo principal: Warp

Warp é o terminal usado pelo autor. Outros terminais (iTerm2, Ghostty, Alacritty, WezTerm, Kitty, Terminal.app) **devem** funcionar mas não são exercitados manualmente nesta feature. iTerm2 em particular pode ter atalho próprio em `Alt + scroll` (scroll horizontal forçado) que precisa ser desabilitado nas Preferences pelo utilizador — **não vamos resolver isso no app**, é configuração do terminal do utilizador.

### 2.5 Velocidade e direção do scroll

- **Pan:** cada evento `ScrollUp`/`ScrollDown`/`ScrollLeft`/`ScrollRight` aplica `PAN_STEP` (5 cells, já constante em `src/input.rs:8`). Não introduzimos aceleração no v0 desta feature — mantém o código simples e consistente com o keyboard pan.
- **Zoom:** cada evento `ScrollUp` (com Alt) aplica `ZOOM_FACTOR` (1.25×); `ScrollDown` aplica `1.0 / ZOOM_FACTOR`. Mesmo factor que `+`/`-`.
- **Direção:** scroll up = pan up (canvas desce visualmente, equivalente a `↑`). Não invertemos ("natural scrolling") — o macOS já faz essa inversão a nível do SO; respeitamos o que o terminal nos entrega.

### 2.6 Mouse capture conflita com seleção/copy do terminal

Habilitar `EnableMouseCapture` faz o terminal **deixar de processar drags do mouse** para selecionar texto enquanto o `jcv` está aberto. Em Warp e iTerm2 a workaround padrão é segurar `Option`/`Alt` durante o drag para fazer seleção bypass. Isso é um custo aceitável e bem conhecido em TUIs (htop, lazygit, k9s, etc. todos têm o mesmo trade-off). **Não tentamos esconder isto**; mencionamos no `--help`/README.

### 2.7 Eventos `ScrollLeft` / `ScrollRight` (touchpad horizontal)

Trackpads modernos enviam scroll horizontal nativo. Tratamos:
- `ScrollLeft` / `ScrollRight` puros → pan horizontal direto (sem precisar de `Shift`).
- Bônus de UX praticamente grátis; código já está no path.

---

## 3. Mapeamento final

| Input | Action emitida | Equivalente teclado |
|---|---|---|
| `ScrollUp` | `Pan { dx: 0, dy: -PAN_STEP }` | `↑` / `k` |
| `ScrollDown` | `Pan { dx: 0, dy: PAN_STEP }` | `↓` / `j` |
| `ScrollLeft` | `Pan { dx: -PAN_STEP, dy: 0 }` | `←` / `h` |
| `ScrollRight` | `Pan { dx: PAN_STEP, dy: 0 }` | `→` / `l` |
| `Shift + ScrollUp` | `Pan { dx: -PAN_STEP, dy: 0 }` | `←` / `h` |
| `Shift + ScrollDown` | `Pan { dx: PAN_STEP, dy: 0 }` | `→` / `l` |
| `Alt + ScrollUp` | `Zoom { factor: ZOOM_FACTOR }` | `+` |
| `Alt + ScrollDown` | `Zoom { factor: 1.0 / ZOOM_FACTOR }` | `-` |
| Outros (botões, drag, move) | `Action::None` | — |

`Ctrl + scroll` fica **livre/reservado** (não mapeado nesta feature).

Quando o help overlay (`?`) está aberto, scroll **não faz nada** (consistente com setas e `+/-`, que também são neutralizadas no overlay).

---

## 4. Tech & implementação (high-level)

Detalhe completo será feito em `agent-skills:planning-and-task-breakdown` depois desta spec aprovada. Esboço:

1. **`Cargo.toml`** — sem novas dependências; crossterm já suporta mouse.
2. **`src/app.rs`** —
   - `TerminalGuard::new`: adicionar `EnableMouseCapture` ao `execute!`.
   - `Drop for TerminalGuard`: adicionar `DisableMouseCapture` antes do `LeaveAlternateScreen`.
   - `event_loop`: adicionar branch `Event::Mouse(m) => app.apply(dispatch_mouse(m, app.help_open))`.
3. **`src/input.rs`** —
   - Nova função pública `dispatch_mouse(MouseEvent, help_open: bool) -> Action`.
   - Reusa `PAN_STEP` e `ZOOM_FACTOR`.
   - Tabela de testes unitários cobrindo todas as 9 linhas do mapeamento da §3 + caso `help_open`.
4. **`src/main.rs` / `--help`** — atualizar texto do keymap para mencionar mouse.
5. **`README.md`** — adicionar linha do mouse na tabela de atalhos + nota sobre seleção de texto com `Option/Alt + drag`.

Sem mudanças em `canvas/`, `layout/`, `render/`, `watcher.rs`.

---

## 5. Code style

Seguir o mesmo estilo de `src/input.rs:25` (função pura `KeyEvent → Action`). A nova função:

```rust
use crossterm::event::{MouseEvent, MouseEventKind, KeyModifiers};

/// Map a mouse event to an [`Action`]. Same purity contract as `dispatch`:
/// no I/O, no state — just a switch statement, fully unit-testable.
pub fn dispatch_mouse(event: MouseEvent, help_open: bool) -> Action {
    if help_open {
        return Action::None;
    }
    let alt = event.modifiers.contains(KeyModifiers::ALT);
    let shift = event.modifiers.contains(KeyModifiers::SHIFT);
    match event.kind {
        MouseEventKind::ScrollUp if alt => Action::Zoom { factor: ZOOM_FACTOR },
        MouseEventKind::ScrollDown if alt => Action::Zoom { factor: 1.0 / ZOOM_FACTOR },
        MouseEventKind::ScrollUp if shift => Action::Pan { dx: -PAN_STEP, dy: 0 },
        MouseEventKind::ScrollDown if shift => Action::Pan { dx: PAN_STEP, dy: 0 },
        MouseEventKind::ScrollUp => Action::Pan { dx: 0, dy: -PAN_STEP },
        MouseEventKind::ScrollDown => Action::Pan { dx: 0, dy: PAN_STEP },
        MouseEventKind::ScrollLeft => Action::Pan { dx: -PAN_STEP, dy: 0 },
        MouseEventKind::ScrollRight => Action::Pan { dx: PAN_STEP, dy: 0 },
        _ => Action::None,
    }
}
```

---

## 6. Testing strategy

- **Unit tests** em `src/input.rs` (`#[cfg(test)] mod tests`) cobrindo todas as 9 linhas da tabela §3 + cenário `help_open == true` retornando `Action::None`.
- **Sem teste de integração** com terminal real (não dá para automatizar mouse num CI sem um pty muito custoso). Verificação manual no Warp listada no §8.
- Builders auxiliares: `fn m(kind: MouseEventKind, modifiers: KeyModifiers) -> MouseEvent` análogo ao `k()` existente.
- Reaproveitar comparação numérica de `factor` (`(factor - X).abs() < f32::EPSILON`) já em uso em `plus_minus_zoom`.

---

## 7. Boundaries

**Always do:**
- Habilitar mouse capture **apenas** dentro do alt screen (entre `EnterAlternateScreen` e `LeaveAlternateScreen`); restaurar no `Drop` mesmo em panic (já garantido pelo `TerminalGuard`).
- Manter `dispatch_mouse` puro e testável (mesmo contrato de `dispatch`).
- Reusar `PAN_STEP` / `ZOOM_FACTOR` — não duplicar constantes.

**Ask first:**
- Mudar valores de `PAN_STEP` / `ZOOM_FACTOR` para mouse (atualmente: reusar os mesmos do teclado).
- Adicionar `Ctrl + scroll` como alias para zoom (atualmente: livre, não mapeado).
- Adicionar aceleração / scroll inertial (atualmente: 1 evento = 1 step).

**Never do:**
- Bloquear keyboard input (mouse adiciona, não substitui).
- Tentar workaround para `Cmd` (não é possível em TUI).
- Habilitar mouse capture fora do alt screen (corromperia o shell do utilizador).

---

## 8. Success criteria

A feature está done quando:

- [ ] Em Warp no macOS, com `jcv tests/fixtures/all-node-types.canvas` aberto:
  - [ ] Scroll puro faz pan vertical (idêntico a setas `↑/↓`).
  - [ ] `Shift` + scroll faz pan horizontal (idêntico a setas `←/→`).
  - [ ] `⌥` direito + scroll faz zoom in/out (idêntico a `+`/`-`).
  - [ ] Pan horizontal nativo do touchpad funciona sem modifier.
  - [ ] Selection de texto com `Option + drag` ainda funciona (workaround conhecida do terminal).
- [ ] Quando o overlay `?` está aberto, scroll é ignorado.
- [ ] `Ctrl-C` e `q` ainda saem limpos; ao sair, o terminal volta ao normal (mouse capture desativado).
- [ ] Todos os atalhos de teclado existentes continuam a funcionar inalterados.
- [ ] CI verde: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.
- [ ] `--help` e README documentam os novos atalhos de mouse.
- [ ] Pelo menos 10 testes unitários novos em `dispatch_mouse` (cobrem §3 inteira + `help_open`).

---

## 9. Risks & open questions

| Risco | Mitigação |
|---|---|
| Warp pode interceptar `Alt + scroll` para alguma feature interna | Verificação manual no §8; se acontecer, documentar workaround ou propor alternativa (ex.: `Ctrl + scroll`) numa segunda spec. |
| Mouse capture quebra fluxo de copy/paste de utilizador | Documentar no README a workaround `Option + drag`. |
| Trackpad gera eventos a uma frequência muito alta → pan/zoom acelera demais | Se for problema na verificação manual, considerar throttle (ex.: 1 evento por 30ms). Não otimizar antes de medir. |
| Terminais sem suporte a mouse (alguns SSH/tmux antigos) | `EnableMouseCapture` falha silenciosamente nesses casos; teclado continua funcional. Documentar no README. |

**Open questions (decidir antes de mergear):**
- [ ] Adicionar `Ctrl + scroll` como alias de zoom (paridade com convenção web)?
- [ ] Ajustar `PAN_STEP` para mouse (ex.: 3 em vez de 5) se sentir-se rápido demais com trackpad?

---

## 10. Verification (gating para sair desta fase)

- [x] Cobre os 6 core areas do template (objective, tech, commands, structure, style, testing, boundaries)
- [ ] Henrique reviu e aprovou
- [x] Success criteria são específicos e testáveis
- [x] Boundaries (Always / Ask first / Never) definidas
- [x] Spec guardada no repo (`docs/SPEC-mouse-scroll.md`)

Quando o checkbox de revisão estiver marcado, avançar para `agent-skills:planning-and-task-breakdown` (ou direto para `incremental-implementation` dado o escopo pequeno — 5 ficheiros, sem nova dependência).
