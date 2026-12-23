# Estado atual do Reforgeon (2026-11-28)

## Resumo

- O Reforgeon hoje é um **launcher e uma CLI em Rust, maduros e bem testados, em volta de um engine de recompilação de PS2 que não é nosso**. Não há nenhum código de runtime (CPU, GPU, áudio, input de jogo) neste repositório: "rodar um jogo" é iniciar o executável que o engine externo gerou.
- Cerca de 88 mil linhas de Rust e de código de interface em 7 crates, mais uma extensão. Cinco releases publicadas (`v0.1.0` a `v0.5.0`); a `v0.6.0` está em PR draft. Só o Windows x64 tem artefato publicado e engine utilizável.
- **Nenhum jogo é jogável pelo launcher ainda.** O melhor resultado é do spike S1, com o engine de terceiros rodado à mão: God of War II chegou ao nível C4 (roda 3.600 quadros com cena 3D), sem confirmação humana de gameplay.
- A arquitetura tem uma costura boa para crescer (o engine é um processo filho atrás de um `trait Engine`), mas **todo o resto assume PS2**: identidade do disco, análise do executável, estágios de build, cartão de memória, textos e nomes.
- O maior bloqueio para Linux e macOS não está neste repositório: o pin de toolchain do engine só tem entradas de Windows. O engine de terceiros já roda em Linux e tem mantenedor de macOS (alegação do autor, não reproduzida aqui).
- Há decisões grandes em aberto que este planejamento precisa fechar: licença (o dono escolheu GPL-3.0, mas o ADR aceito ainda diz MIT/Apache), engine nativo dentro do repositório (ADR-0013 e ADR-0014 em rascunho, fora do Git), nomes técnicos (`ps2-reforge`, `reforge-*`) e o fluxo simples de build (EPIC-025 em rascunho).
- A conversa com o ChatGPT acerta a direção geral e os repositórios que cita existem, mas erra ou omite pontos que mudam decisões: licenças não livres, projetos arquivados, o "motor de PSP de primeira escolha" parado há três meses e uma pilha (Tokio, SQLite, core MIT) que contradiz decisões já tomadas aqui.

> Este documento é uma fotografia tirada **antes** das decisões de 2026-11-28. O que o mantenedor decidiu depois está nos ADRs 0015 a 0019 e no status dos ADRs 0013 e 0014; a fila de trabalho resultante está em `docs/plans/00-roadmap.md`. Os rascunhos citados abaixo como "locais" (ADR-0013, ADR-0014, EPIC-025 e EPIC-026) foram versionados no mesmo dia.

## 1. Método e limites

- Base lida: a branch `release/v0.6.0` no commit `1e56610` (PR #7, draft), mais os rascunhos locais ainda não versionados de ADR-0013, ADR-0014, EPIC-025 e EPIC-026. O levantamento de código foi feito sobre `961d107` (27 commits de `saves` acima da `v0.5.0`) e as diferenças até `1e56610` foram conferidas à parte.
- Nada foi compilado nem executado nesta etapa. Contagens de teste são ocorrências de `#[test]` no código, não uma execução.
- Classes de evidência usadas neste documento, as mesmas de `docs/research/`: **[verificado]** (lido no código, no Git ou na fonte oficial nesta sessão), **[alegação]** (afirmação do autor de um projeto), **[inferência]** e **[resultado local]** (medido antes neste projeto).
- Fatos sobre projetos externos foram consultados em 2026-11-28 pela API do GitHub e pelos arquivos de licença e README de cada repositório.

## 2. O que existe e funciona

### 2.1 Crates

| Crate | Linhas | Testes | O que faz | Situação |
| --- | --- | --- | --- | --- |
| `reforge-disc` | 5,3 mil | 122 | Abre ISO 9660 (setor de 2048) e CHD, lê `SYSTEM.CNF`, identifica o jogo, calcula SHA-256 por streaming, exporta ISO | Completo no escopo. Sem UDF, sem BIN/CUE, sem multi-trilha |
| `reforge-analysis` | 7,3 mil | 176 | Lê o ELF MIPS de 32 bits, lista segmentos e seções, **classifica** cada palavra em 22 classes de instrução do R5900, conta chamadas, detecta stubs de syscall, janelas candidatas de microcódigo VU e módulos IRX | Completo no escopo. É um classificador, não um decodificador: não extrai operandos, não monta CFG, não tem IR |
| `reforge-engine` | 11,7 mil | 209 | `trait Engine` (`status`, `prepare`, `verify`, `build`, `run`), download e verificação da toolchain, supervisão de processos, leitura da saída do engine | Completo para Windows. Uma única implementação (`NativeRecomp`) |
| `reforge-core` | 34 mil | 648 | Biblioteca de jogos, jobs e agendador, barramento de eventos, travas entre processos, escrita atômica, recuperação de falhas, settings, saves, patches, relatório de compatibilidade, `doctor` | Núcleo completo. Patches e relatório são parciais (seção 3) |
| `reforge-cli` | 12,6 mil | 253 | Binário `reforge`: `identify`, `analyze`, `library`, `engine`, `build`, `run`, `report`, `config`, `patch`, `saves`, `doctor`, com saída humana e JSON Lines | Tudo ligado ao core, exceto `patch lookup` |
| `reforge-app` | 11,5 mil | 96 | Launcher de então: biblioteca, detalhe, jobs, engine, settings; navegação por teclado e camada de input | Entrega 1 feita. Sem gestão de patches, saves e relatório na GUI |
| `reforge-oracle` | 5,5 mil | 137 | Cliente somente leitura do protocolo PINE e harness de comparação de memória contra o PCSX2 | Completo e **sem nenhum consumidor** |
| `extensions/gh3` | 4,2 mil | 81 | Extensão opcional de Guitar Hero III: parsing de `.chart` e `song.ini` | Parcial: o conversor devolve erro e o binário só imprime a versão |

Fonte: leitura do código em `961d107` [verificado]. A soma local de testes do workspace relatada na última integração foi 1.672 aprovados, 0 falhos [resultado local, não repetido aqui].

### 2.2 Qualidade e processo

- `unsafe_code = "forbid"` no workspace inteiro; não há FFI nem bloco `unsafe` em nenhuma crate (o app de então usava `deny` só porque o código gerado pelo toolkit de interface exigia) [verificado].
- Clippy pedantic, com `unwrap`, `expect`, `panic` e `todo` negados. Zero marcadores `TODO`/`FIXME` no código; o trabalho adiado é rastreado por identificadores (`TASK-NNN`, `B-N`, `TD-NNN`) [verificado].
- Nenhum cliente HTTP em Rust: downloads usam o `curl` do sistema, com caminho absoluto confiável, limite de tamanho e conferência de SHA-256 [verificado].
- Dependências por lista de permissão, versões exatas, `cargo-deny` no CI [verificado].
- CI em `release/v0.6.0`: testes em Ubuntu e Windows; jobs de build e teste do launcher em macOS (Apple Silicon e Intel), Linux x64 e ARM64 e Windows ARM64, adicionados pelo EPIC-024 e ainda em estabilização [verificado no workflow].
- Release: arquivo portátil para Windows x64, SBOM, textos de licença, `SHA256SUMS` e atestado de proveniência; instalador Inno Setup e manifesto de atualização integrados na `v0.6.0` [verificado nos workflows e no estado local].
- Documentação extensa e coerente entre si no geral: 12 ADRs, 11 PRDs com matriz de rastreabilidade, 5 SDDs, 24 épicos, 20 documentos de pesquisa, registro de dívida técnica com 31 entradas, site em Astro.

### 2.3 Engine atual

- O engine é um fork (`ps2-reforge-engine`, em repositório separado) do `exoteric33/ps2-native-recomp`, licença MIT, fixado no commit `955a125`. São cerca de 76 mil linhas de C++ mais shaders WGSL [verificado no ADR-0014 em rascunho].
- O adaptador baixa nove arquivos fixados por hash (llvm-mingw, CMake, Ninja, Python embutido, MinGit, busybox, wgpu-native, SDL2 e DXC), roda os scripts do engine e depois `port.sh <jogo> <disco> --native-only` [verificado em `builtin_pin.toml` e no adaptador].
- O engine traduz o código da CPU principal para C++, compila com clang e liga com um runtime que emula o resto do console: GS em compute shaders (WebGPU via wgpu-native), IOP por interpretador, VU1 traduzida mais interpretador, kernel HLE sem BIOS [alegação do autor, lida no README e nos fontes na pesquisa anterior].
- **O engine precisa de um compilador C++ na máquina do usuário, também durante o jogo**, para código visto pela primeira vez em runtime [verificado nos fontes, `live_build.cpp`; caminho nunca medido aqui].
- Um `engine prepare` real passou no Windows (379 s, verificação 336/0) e um ELF sintético rodou [resultado local].

### 2.4 Resultados de compatibilidade

| Título | Nível | Evidência |
| --- | --- | --- |
| God of War II | C4 mostrado; C6 provável, não confirmado | Spike S1: build em 193 s, 3.600 quadros, cerca de 3x o tempo real sem janela |
| Justice League Heroes | C4 | 18.000 quadros estáveis; só vídeos e menus |
| Guitar Hero III | C3 | Trava na inicialização depois de carregar o módulo de áudio do IOP |
| God of War, Budokai Tenkaichi 3, Marvel: Ultimate Alliance | C1 | Só identificados |

Todos são [resultado local] do spike S1, com o engine de terceiros rodado à mão, **não pelo launcher**. Nenhum teste manual com controle foi feito.

## 3. O que não existe ou não está ligado

| Item | Situação | Onde está registrado |
| --- | --- | --- |
| Jogo jogável pelo launcher | Não demonstrado | README, matriz de compatibilidade |
| Runtime próprio (CPU, GPU, áudio, input) | Não existe neste repositório | ADR-0002, ADR-0008 |
| Decodificador de instruções, CFG ou IR em Rust | Não existe | `reforge-analysis` é só classificador |
| Segundo engine ou segundo console | Não existe; `EngineKind` tem uma variante | `contract.rs` |
| Engine em Linux, macOS ou Android | Não utilizável: o pin só tem toolchain de Windows | `builtin_pin.toml` |
| Patches aplicados ao jogo | O conjunto habilitado nunca chega ao engine | EPIC-011, bloqueios B-1 a B-8 |
| Busca online de patches | `trait` sem implementação | B-5 |
| Mods | Só a pasta existe | EPIC-012 |
| `run.backend` e `run.fullscreen` | Guardados e não repassados ao engine | SDD-030 O-10 |
| Menu F1 dentro do jogo | Metade do launcher entregue; metade do runtime não iniciada | EPIC-021 |
| Oráculo diferencial em uso | Biblioteca pronta, sem binário e sem consumidor | EPIC-014 |
| Gamepad real | Camada de input existe; nenhum controle físico testado | EPIC-013 |
| Limites de memória e job objects no Windows | Ausentes; filhos podem ficar órfãos | B-6, TD-019 |
| Recuperação de órfãos | Só funciona no Linux (`/proc`) | TD-021 |
| Assinatura de código | Windows sem assinatura; macOS ad hoc, sem notarização | ADR-0011, EPIC-024 |
| Android | Nada: sem alvo de build, sem backend de interface para Android, sem caso de diretório de dados | — |

## 4. Arquitetura atual

```mermaid
flowchart TB
    app[reforge-app<br/>GUI, GPL-3.0-only]
    cli[reforge-cli<br/>binário reforge]
    core[reforge-core<br/>biblioteca, jobs, settings,<br/>saves, patches, relatório]
    disc[reforge-disc<br/>ISO 9660, CHD, SYSTEM.CNF]
    analysis[reforge-analysis<br/>classificador R5900, IRX, VU]
    eng[reforge-engine<br/>trait Engine, pins, processos]
    oracle[reforge-oracle<br/>PINE, sem consumidor]
    ext[[Engine de PS2 em C++<br/>repositório separado<br/>processo filho]]
    game[[Jogo construído<br/>processo filho]]

    app --> core
    cli --> core
    core --> disc
    core --> analysis
    core --> eng
    eng --> disc
    eng -. scripts, stdout .-> ext
    ext -. gera .-> game
    eng -. inicia .-> game
```

- **Camadas fixas.** App e CLI dependem só do core; nada depende para cima. Tudo o que a GUI faz existe antes na CLI com saída JSON (ADR-0009).
- **Engine como processo filho.** O launcher nunca liga código do engine. O contrato (`ENGINE_CONTRACT_VERSION = 1`) é do projeto; o protocolo real é a leitura de linhas de texto do `stdout` dos scripts do engine (`== [n/6] nome`), não um formato estruturado.
- **Dados.** Um diretório de dados por usuário, com `library.json`, `games/<GameId>/` (identidade, análise, settings, saves, patches, relatórios) e `builds/<GameId>/<BuildId>/`. Todo arquivo persistido tem `schema_version`.
- **Disco.** A imagem do usuário é somente leitura; o engine recebe uma cópia privada selada.
- **Sem lógica por jogo no código universal.** Caso especial vira arquivo de dados na pasta do jogo.

## 5. Acoplamento a PS2

Para virar plataforma de vários consoles, estes são os pontos em que o código assume PS2 [verificado no código, salvo indicação]:

| Camada | O que é específico de PS2 | O que já é genérico |
| --- | --- | --- |
| Identidade | `GameId` no formato `AAAA-DDDDD`, exigência de `SYSTEM.CNF`, erro `NotPs2Disc`, tabela de regiões por prefixo de serial, mídia CD/DVD por contagem de setores | Leitor ISO 9660, leitor CHD, hashing, limites. O `trait SectorSource` é uma costura pronta, hoje privada à crate |
| Análise | A crate inteira (R5900, IOP, VU) | Nada; vira uma implementação entre várias |
| Contrato do engine | `StageName` com seis estágios fixos, `RunRequest.memory_card`, enum `Backend`, leitura de `ps2run exited` e de `.pnach`, variáveis `PS2_*`, nome do executável | O `trait Engine`, a fábrica `engine_for`, a injeção `Arc<dyn Engine>` no core, os traits `Launcher`, `ArtifactSource` e `Extractor`, a supervisão de processos |
| Core | `GameId` como chave de tudo, `card.ps2`, lista de regiões do relatório, varredura de `.IRX`, reexporta `SystemCnf` | Agendador, eventos, travas, escrita atômica, recuperação, mecânica de settings, layout, validação de caminhos, `doctor`, armazenamento de patches |
| CLI e app | Tipo de argumento `GameId`, textos, pasta de dados `ps2-reforge` | Estrutura de comandos, renderização, ponte de eventos |
| Oráculo | Alvo e porta padrão do PCSX2 | O protocolo PINE é genérico [inferência] |

Leitura: a generalização é um trabalho de **tipos e contratos**, não de reescrita. O que é caro (agendador, armazenamento, recuperação, GUI) já independe do console. Seriais de PSP como `ULUS-10041` cabem no formato atual de `GameId` [inferência], e o UMD também é ISO 9660 com setor de 2048 [inferência a confirmar em teste].

## 6. Bloqueios por sistema operacional

| Sistema | Launcher e CLI | Engine (construir e rodar jogos) |
| --- | --- | --- |
| Windows x64 | Publicado, sem assinatura | Funciona: `prepare` real passou |
| Windows ARM64 | Job de CI novo, não testado em hardware | As ferramentas fixadas são programas x64 |
| Linux x64 e ARM64 | Compila e testa no CI; pacote experimental | Sem toolchain no pin; `prepare` não produz nada utilizável [inferência do código] |
| macOS Apple Silicon e Intel | Jobs de CI novos; pacote ad hoc, não notarizado, nunca aberto em hardware real | Sem toolchain no pin |
| Android | Não existe | O modelo atual (baixar toolchain, compilar C++ no aparelho, iniciar processos filhos com `curl`, `tar`, `bash`) não se aplica |

O caminho de Linux e macOS depende mais do engine do que do launcher: é preciso fixar toolchains por sistema e trocar os scripts PowerShell do `prepare` por algo portátil. No Android, o modelo inteiro de "compilar na máquina do usuário e iniciar um filho" precisa de outra forma (compilar no desktop e exportar o pacote).

## 7. Decisões e documentos em aberto

| Assunto | Situação | Efeito neste planejamento |
| --- | --- | --- |
| Licença do projeto | ADR-0001 (aceito) diz crates `MIT OR Apache-2.0` e app GPL-3.0. O dono escolheu depois "GPL-3.0, com engine e partes do PCSX2 incorporados". O ADR-0013 que formaliza isso está em rascunho local, com status Proposed, e não foi aceito | Toda recomendação de porte de código GPL depende de fechar isto primeiro |
| Engine dentro do repositório | ADR-0014 e EPIC-026 em rascunho local: importar o C++ sem mudanças, manter processo filho, portar módulos um a um com medição. Três decisões bloqueiam a Entrega 1 | Define se "Rust por padrão" significa reescrever o engine ou conviver com C++ |
| Fluxo simples (soltar a ISO, escolher pasta, Build) | EPIC-025 em rascunho local, revisado, não implementado | A UI nova deve nascer deste fluxo |
| Nome | Marca REFORGEON decidida; renomeação de textos entregue na branch `chore/rename-reforgeon`, não integrada. Nomes técnicos (crates `reforge-*`, binários, pasta de dados `ps2-reforge`, fork do engine) seguem sem decisão | Uma plataforma de vários consoles com pasta de dados `ps2-reforge` é dívida visível |
| Atualização automática | ADR-0012 Proposed | Fora do escopo desta virada |
| Itens não iniciados deixados para a nova direção | Implementação de 025 e 026, EPIC-012, 015, 018, 019, restos de 013, 020 e 023, metade de runtime do 021, fase 2 do 024 | Precisam ser reavaliados contra o novo objetivo, não só continuados |

## 8. Dívidas técnicas

Além das 31 entradas de `docs/development/tech-debt.md`, o levantamento desta sessão encontrou:

1. **Documentos que se contradizem com o código.** `docs/architecture/overview.md`, `docs/adrs/README.md` e o resumo do roadmap ainda dizem "No code exists yet" e "28 passing tests". O `AGENTS.md` lista cinco crates e diz que `reforge-app` vem "depois do gate". O README em `release/v0.6.0` ainda usa PS2-REFORGE, o endereço antigo do repositório e a licença antiga.
2. **Protocolo com o engine por raspagem de texto.** Frágil para um engine, inviável como contrato para vários. Precisa virar um protocolo estruturado e versionado antes do segundo engine.
3. **Código pronto e desligado.** O oráculo sem consumidor, o conjunto de patches nunca aplicado, `backend` e `fullscreen` não repassados, pasta de mods vazia, binário da extensão de GH3 como placeholder.
4. **Duplicações.** Resolução do diretório de dados na CLI e no app; tabelas de nomes de dispositivo do Windows em três crates; checagem de reparse point em três lugares; quatro engines falsos de teste, um por crate.
5. **Arquivos grandes.** Nove arquivos acima de mil linhas, entre eles `controller.rs` do app (1.451), `settings.rs` e `scheduler.rs` do core (1.438 cada).
6. **Endurecimento de caminhos centrado em Windows.** Cerca de 35 `cfg(windows)` só em `user_path.rs`; o lado Unix compila, mas é mais raso e só é exercitado no CI.
7. **GUI atrás da CLI.** Preparar e verificar o engine, patches, saves e relatório não existem na GUI.
8. **Dependência de um engine jovem.** O upstream tem um mês de vida, um autor principal e desenvolvimento assistido por IA; a auditoria de proveniência cobre só o commit fixado. Há lacunas de atribuição conhecidas (libchdr, código de ECC do cartão) a resolver antes de qualquer importação.
9. **Disco da máquina de desenvolvimento.** 36 GB livres de 932 GB no momento desta leitura; builds de várias worktrees e clones de referência competem por esse espaço [resultado local].

## 9. A conversa com o ChatGPT, afirmação por afirmação

Legenda: **Confirmado** (verificado nesta sessão na fonte), **Contestado** (a fonte diz outra coisa ou falta uma ressalva que muda a decisão), **Não verificado** (sem fonte primária lida).

### 9.1 Sobre o próprio projeto

| Afirmação | Veredito | Evidência |
| --- | --- | --- |
| Versão 0.5.0, Rust, toolkit de interface de então, engine externo com contrato próprio, Windows x64 como primeiro alvo, nenhum jogo jogável pelo launcher | Confirmado | `Cargo.toml`, README, matriz de compatibilidade |
| "A engine externa permite implementar novas engines sem reescrever GUI, biblioteca, saves" | Confirmado em parte | O `trait Engine` existe, mas seus tipos são de PS2 (seção 5). Um segundo engine exige mudar o contrato antes |
| "Generalizar o contrato com `GuestPlatform`, `BuildTarget`, `ArtifactFormat`" | Direção razoável | É o que a seção 5 pede. O esboço de código é ilustrativo, não um desenho validado |
| Core `MIT OR Apache-2.0` como recomendação final | Contestado | O dono decidiu ir para GPL-3.0 depois dessa conversa; o ADR ainda não reflete |
| Pilha "definitiva" com Tokio e SQLite | Contestado | O projeto não usa runtime assíncrono nem banco: arquivos JSON e TOML com `schema_version`, lista de dependências fechada. Adotar exigiria reverter decisões aceitas sem ganho demonstrado |
| "Interface nativa em Rust continua coerente; sem Electron" | Confirmado | Já é o que existe |

### 9.2 Sobre projetos de PS2 e Android

| Afirmação | Veredito | Evidência |
| --- | --- | --- |
| `ran-j/PS2Recomp` tem um diretório `android/` com NDK, Gradle e CMake e o comando `./gradlew assembleRelease` | Confirmado | [`android/README.md`](https://github.com/ran-j/PS2Recomp/blob/main/android/README.md) lido: Android SDK 34, NDK, CMake 3.22.1. Ressalvas: licença GPL-3.0, runner com raylib, exige trabalho manual por jogo |
| "É provavelmente sua referência inicial mais importante para Android" | Contestado | É GPL-3.0 e não é o engine que o projeto usa. Serve como prova de que o empacotamento é possível, não como base de código enquanto a licença não for decidida |
| O engine atual (`ps2-native-recomp`) como base da abordagem de PS2 | Confirmado | É o pin atual. O README dele declara Windows e Linux, e macOS com mantenedor próprio e build no CI [alegação] |
| PS2 → Linux e macOS com "viabilidade alta" | Confirmado em parte | O runtime desenha por wgpu-native (Direct3D 12, Vulkan, Metal) e usa SDL2. No Reforgeon falta fixar toolchain e portar o `prepare` |
| PS2 → Android com "viabilidade alta" | Contestado | Há um obstáculo que a conversa não menciona: o engine compila código novo **durante o jogo** com um compilador C++ local. Isso não existe no Android; exige um fallback por interpretador ou JIT. Ver `01-viabilidade-por-plataforma.md` |
| Play! como referência de runtime PS2 em Android e ARM64 | Confirmado | [README](https://github.com/jpd002/Play-): Windows, macOS, UNIX, Android, iOS e web; BIOS HLE embutido; licença BSD de 2 cláusulas (arquivo `License.txt` lido). É a única base de PS2 madura, com JIT ARM64 e licença permissiva |
| PCSX2 como oráculo de PS2 | Confirmado | Já é o alvo do `reforge-oracle`. Licença GPL-3.0-or-later |
| "A partir do Android 10, apps não podem executar binários do diretório gravável do app" | Confirmado | [Mudanças de comportamento do Android 10](https://developer.android.com/about/versions/10/behavior-changes-10): "Untrusted apps that target Android 10 cannot invoke `execve()` directly on files within the app's home directory" |
| "A Google Play restringe download de código executável" | Confirmado | [Política da Play](https://support.google.com/googleplay/android-developer/answer/9888379): "an app may not download executable code (such as dex, JAR, .so files) from a source other than Google Play". O texto trata de apps na loja; APK instalado por fora não é citado |
| "Bibliotecas nativas precisam suportar páginas de 16 KB" | Confirmado | [Guia de 16 KB](https://developer.android.com/guide/practices/page-sizes): exigido na Play para apps com alvo Android 15 ou superior; "NDK version r28 and higher compile 16 KB-aligned by default" |
| "Começar compilando no PC e exportando o APK" | Confirmado como única opção realista | Decorre das duas primeiras linhas: o aparelho não pode rodar um compilador baixado nem carregar código gerado fora do pacote sem violar a recomendação da plataforma |

### 9.3 Sobre projetos de PSP

| Afirmação | Veredito | Evidência |
| --- | --- | --- |
| PPSSPP é GPL-2.0-or-later, HLE, sem BIOS | Confirmado | [README](https://github.com/hrydgard/ppsspp): "Originally released under the GPL 2.0 (and later)"; "No BIOS file required to play, PPSSPP is an HLE emulator" |
| `jessicanataliagta/PSPRecomp`: MIT, C++20, perfil de GTA Vice City Stories em DirectX 12 | Confirmado | README e API. 265 estrelas |
| "Minha primeira escolha para investigar uma engine externa de PSP" | Contestado | Último push em 2026-08-28, sem nenhuma release. Cada jogo exige um **perfil escrito à mão** com endereços, HLE e renderização próprios: é um framework para ports, não um engine genérico de "soltar a ISO". O build atual do perfil exige Visual Studio 2022 |
| `sp00nznet/psprecomp`: MIT, C11, usa emuladores só como oráculo | Confirmado | README e `docs/ORACLE.md` citado nele. Ativo (push em 2026-11-21), 48 estrelas |
| `wizardengineer/psprecomp`: GPL-2.0, pipeline em Rust que emite C++17, Ghidra, SDL2 e OpenGL | Confirmado | README. Um único jogo verificado (Patapon); o autor declara o código "largely AI-generated" |
| `sal063/PSP-recompilation-project`: GPL-2.0-or-later, SDL3 e Vulkan, HLE derivado do PPSSPP | Confirmado | Arquivo `LICENSE` lido; a derivação do PPSSPP é afirmada pelo README do `sp00nznet/psprecomp`. Último push em 2026-06-14 |
| `Jstar269/Nakagawa-Recomp`: GPL-3.0, "importa a ISO, faz o build e executa", experimental, Windows | Confirmado | README: GPL-3.0-or-later, Windows 11 x64, "one game is playable so far". É o **produto mais parecido com o Reforgeon** já existente, para PSP |
| `anthonyhfm/psprism` | Confirmado que existe | GPL-3.0, 9 estrelas, último push em 2026-09-04 |
| PSPSDK, uOFW e pspautotests como base para implementar sem copiar o PPSSPP | Confirmado em parte | PSPSDK é BSD e uOFW tem texto de licença no estilo MIT (arquivos lidos). O **pspautotests não tem licença**: o arquivo diz "TO FILL WITH THE LEAST RESTRICTIVE COMPATIBLE LICENSE". Pode ser usado localmente como teste, não redistribuído nem copiado |
| "PSP é potencialmente mais simples que PS2" | Plausível | Uma CPU principal, sem TLB, fronteira de sistema por bibliotecas (`sce*`) em vez de hardware [alegação do README do `sp00nznet/psprecomp`, coerente com a documentação pública]. Não é uma medição |
| Percentuais de código compartilhado entre PS2 e PSP (95%, 85%, 60%...) | Não verificado | A própria conversa diz que é estimativa. Não usar como dado |

### 9.4 Sobre outros consoles

| Afirmação | Veredito | Evidência |
| --- | --- | --- |
| Todos os repositórios citados existem | Confirmado | 40 repositórios consultados na API do GitHub em 2026-11-28; nenhum inexistente |
| `plaught-armor/ps-recomp` como recompilador de PS1 | Confirmado em parte | O README diz "PlayStation and PlayStation 2". GPL-3.0, escrito em Odin, 2 estrelas |
| DuckStation como emulador de referência de PS1 | Contestado | A licença atual é **CC BY-NC-ND 4.0** (arquivo `LICENSE` lido): proíbe obras derivadas e uso comercial. Serve só como oráculo executado à parte |
| NWiiRecomp e nWiiURecomp como demonstração para Wii e Wii U | Contestado | Os dois estão **arquivados** desde agosto de 2026 e usam uma licença própria "Modified MIT with Commercial Restrictions", que não é livre |
| `sp00nznet/gcrecomp` para GameCube | Confirmado que existe | MIT, 10 estrelas, parado desde 2026-08-21 |
| XenonRecomp e ReXGlue para Xbox 360 | Confirmado | XenonRecomp: MIT, sem push desde 2025-08. ReXGlue: BSD de 3 cláusulas com partes derivadas do Xenia (arquivo `LICENSE` lido), release `v0.12.0` em 2026-11-28 |
| Projetos para PS4, PS5, Xbox Series e outros consoles ainda à venda existem | Confirmado que existem | Licenças lidas na API: quase todos GPL ou AGPL. A conversa já os trata como experimentais |
| Ordem "N64 10, PSP 9,5, Xbox 360 9,5..." | Não verificado | É opinião. A ordem recomendada com justificativa está em `02-tradeoffs.md` |
| "Recompilação estática não garante desempenho superior" | Confirmado | A pesquisa anterior do projeto já registrava: o engine atual é mais lento que o PCSX2 nas cenas medidas pelo próprio autor [alegação] |
| "Universalidade é propriedade da arquitetura, não promessa de compatibilidade" | Confirmado | É a conclusão da pesquisa anterior (`index.md`, "Findings that challenge the initial assumptions") |

### 9.5 O que a conversa não diz e importa

1. **Todo recompilador genérico é um emulador com núcleo de CPU compilado antes.** GPU, áudio, coprocessadores e sistema continuam emulados em runtime. A conversa fala em "Pure AOT" como modo de produto; para PS2 isso não existe em nenhum projeto que rode jogos comerciais sem configuração por jogo (pesquisa anterior, confiança alta).
2. **O usuário precisa de um compilador.** O modelo "soltar a ISO e gerar um executável" exige baixar e rodar clang na máquina de quem joga. No desktop já é assim hoje; no Android, não é possível no aparelho.
3. **Licenças decidem a arquitetura mais do que a técnica.** Quase todo o conhecimento maduro (PCSX2, PPSSPP, Dolphin, RPCS3) é GPL. A conversa recomenda core permissivo e, ao mesmo tempo, estudar esses códigos a fundo; as duas coisas juntas pedem disciplina de clean-room que custa caro.
4. **Ports famosos são trabalho por jogo.** Zelda64Recomp e UnleashedRecomp têm equipes, símbolos de projetos de decompilação e meses de ajuste por título. Não são evidência de que "qualquer ISO" funciona.

## 10. Não verificado nesta etapa

- Nenhum build ou teste foi executado; os números de teste e de CI vêm do código e do registro local.
- O comportamento dos jobs novos de macOS, Linux ARM64 e Windows ARM64 em `1e56610`.
- O conteúdo das branches de trabalho ainda não integradas (`chore/rename-reforgeon`, `epic/021-in-game-menu`, `epic/022-reforgeon-brand`).
- Qualquer alegação de compatibilidade de jogos feita por projetos de terceiros.
- Arquivos de licença individuais dentro dos repositórios de referência (só o arquivo raiz e os metadados foram lidos).
