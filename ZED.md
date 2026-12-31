# Guia Rápido de Atalhos do Zed IDE (Windows)

Guia prático dos principais atalhos do **Zed** no Windows (pensado para quem vem do VS Code / Cursor).

> **Dica:** Na sua configuração atual (`%APPDATA%\Zed\settings.json`):
>
> - **Sidebar esquerda:** Árvore de arquivos do projeto (`Project Panel`) e estrutura do código (`Outline Panel`)
> - **Sidebar direita:** Arquivos alterados e diff do Git (`Git Panel`)

---

## Painéis e Navegação de Interface

| Ação | Atalho (Windows) |
| --- | --- |
| Abrir / fechar **Sidebar esquerda (Arquivos do projeto)** | `Ctrl + Shift + E` ou `Ctrl + B` |
| Abrir / fechar **Sidebar direita (Git / arquivos alterados)** | `Ctrl + Shift + G` |
| Abrir **Diff completo do Git** (`git: diff`) | `Ctrl + Shift + P` → digite `git: diff` |
| Abrir / fechar **Terminal integrado** | ``Ctrl + ` `` ou `Ctrl + J` |
| Abrir **Command Palette** (todos os comandos) | `Ctrl + Shift + P` ou `F1` |
| Abrir **Configurações (`settings.json`)** | `Ctrl + ,` |
| Abrir **Atalhos de teclado (`keymap.json`)** | `Ctrl + K` depois `Ctrl + S` |
| Abrir **Extensões** | `Ctrl + Shift + X` |
| Fechar painel inferior / dock ativo | `Ctrl + J` |
| Alternar foco para a dock direita | `Ctrl + Alt + B` |
| Zoom da fonte / interface | `Ctrl + =` / `Ctrl + -` / `Ctrl + 0` |

---

## Arquivos e Abas

| Ação | Atalho (Windows) |
| --- | --- |
| Busca rápida de arquivo (Quick Open) | `Ctrl + P` |
| Novo arquivo | `Ctrl + N` |
| Salvar arquivo | `Ctrl + S` |
| Salvar todos os arquivos | `Ctrl + K` depois `S` |
| Fechar aba atual | `Ctrl + W` |
| Reabrir última aba fechada | `Ctrl + Shift + T` |
| Alternar entre abas abertas | `Ctrl + Tab` / `Ctrl + Shift + Tab` |
| Dividir editor à direita / abaixo | `Ctrl + K` depois `→` (ou `↓`) |
| Navegar entre painéis divididos | `Ctrl + K` depois `Ctrl + ← / → / ↑ / ↓` |
| Revelar arquivo atual na sidebar esquerda | `Shift + Alt + R` (ou Command Palette: `project panel: reveal`) |

---

## Busca e Substituição

| Ação | Atalho (Windows) |
| --- | --- |
| Buscar no arquivo atual | `Ctrl + F` |
| Substituir no arquivo atual | `Ctrl + H` |
| Buscar em **todo o projeto** | `Ctrl + Shift + F` |
| Ir para **símbolo no arquivo** (funções, structs, classes) | `Ctrl + Shift + O` |
| Ir para **símbolo no projeto inteiro** | `Ctrl + T` |
| Ir para linha específica | `Ctrl + G` |

---

## Edição de Código

| Ação | Atalho (Windows) |
| --- | --- |
| Comentar / descomentar linha | `Ctrl + /` |
| Duplicar linha para baixo / cima | `Alt + Shift + ↓` / `Alt + Shift + ↑` |
| Mover linha para cima / baixo | `Alt + ↑` / `Alt + ↓` |
| Deletar linha inteira | `Ctrl + Shift + K` |
| Selecionar próxima ocorrência (multi-cursor) | `Ctrl + D` |
| Selecionar todas as ocorrências | `Ctrl + Shift + L` |
| Adicionar cursor acima / abaixo | `Ctrl + Alt + ↑` / `Ctrl + Alt + ↓` |
| Expandir / encolher seleção semântica | `Shift + Alt + →` / `Shift + Alt + ←` |
| Formatar documento | `Shift + Alt + F` |
| Desfazer / Refazer | `Ctrl + Z` / `Ctrl + Shift + Z` (ou `Ctrl + Y`) |

---

## Inteligência de Código (LSP — Rust, TS, Python, Go, C++)

| Ação | Atalho (Windows) |
| --- | --- |
| Ir para definição (`Go to Definition`) | `F12` (ou `Ctrl + Clique`) |
| Ver todas as referências | `Shift + F12` |
| Renomear símbolo no projeto | `F2` |
| Ações rápidas / Quick Fix (auto-import, correções) | `Ctrl + .` |
| Mostrar documentação / tipo (Hover) | `Ctrl + K` depois `Ctrl + I` |
| Próximo erro / diagnóstico | `F8` |
| Abrir painel de **Diagnósticos / Problemas** | `Ctrl + Shift + M` |
| Voltar / avançar histórico de navegação | `Alt + ←` / `Alt + →` |

---

## Git no Zed (Sidebar Direita)

| Ação | Como fazer |
| --- | --- |
| Abrir painel do Git na direita | `Ctrl + Shift + G` |
| Ver diff de um arquivo modificado | Clique no arquivo no Git Panel (abre o Multi-Buffer Diff) |
| Stage / Unstage de arquivo | Clique no checkbox ao lado do arquivo ou `Alt + Y` em um hunk |
| Reverter (restore) um trecho alterado | Coloque o cursor no hunk → `Ctrl + Shift + P` → `git: restore` |
| Ver diff inline no editor (por hunk) | `Ctrl + Shift + P` → `editor: expand all diff hunks` |
| Ir para próxima / anterior alteração Git | `F7` / `Shift + F7` |
| Fazer commit direto pelo painel | Digite a mensagem na caixa do Git Panel e aperte `Ctrl + Enter` |

---

## Dicas de Ouro do Zed

1. **Multi-buffers (o superpoder do Zed):** Quando você busca no projeto (`Ctrl + Shift + F`) ou abre o **Project Diff** do Git, o Zed abre todos os arquivos afetados em uma única aba editável — você pode editar código direto dentro do diff ou dos resultados da busca e apertar `Ctrl + S` para salvar tudo de uma vez!
2. **Base Keymap estilo VS Code:** Se algum atalho estiver diferente do que você está acostumado no VS Code, abra `Ctrl + ,` e confira `"base_keymap": "VSCode"`.
3. **Recarregar configurações:** O Zed recarrega `settings.json` instantaneamente ao salvar — não precisa reiniciar (para algumas extensões novas, abrir um arquivo da linguagem ou reiniciar o Zed inicia o download automático).
