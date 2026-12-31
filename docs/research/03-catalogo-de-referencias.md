# Catálogo de referências: recomps, emuladores e infraestrutura (2026-11-28)

## Resumo

- Cerca de 120 repositórios consultados na API do GitHub em 2026-11-28. Para cada um: licença, linguagem, último push, técnica e o que serve ao Reforgeon. Onde o GitHub não classificou a licença, o arquivo de licença foi lido.
- **Recompilação estática de console virou um campo cheio em 2026**, mas quase tudo é jovem, de um autor só e por jogo. Projetos com história longa e muitos contribuidores continuam sendo os emuladores.
- **Para PS2 e PSP existe base permissiva suficiente para não depender de GPL**: engine atual (MIT), Play! (BSD, com JIT ARM64 e Android), `sp00nznet/psprecomp` e `PSPRecomp` (MIT), PSPSDK (BSD), uOFW (MIT), rabbitizer (MIT, decodifica R3000, Allegrex e R5900).
- **O conhecimento mais profundo está em código GPL**: PCSX2, PPSSPP, Dolphin, RPCS3, Vita3K. Usá-los como oráculo (processo separado) não afeta a licença; portar código deles, sim.
- Três referências têm licença que impede reuso e não devem ser fonte de código em nenhum cenário: DuckStation (CC BY-NC-ND 4.0), `psxrecomp` (PolyForm Noncommercial) e NWiiRecomp (MIT modificada com restrição comercial, arquivado).
- Os clones locais recomendados estão na seção 7. A lista com commit e motivo de cada clone fica em `references/REFERENCES.md`, fora do Git.

## 1. Como ler

- **Licença**: identificador SPDX da API do GitHub; "(arquivo)" indica que o arquivo de licença foi lido porque a API devolveu `NOASSERTION`.
- **Técnica**: *estático* (traduz o código do jogo antes de rodar), *JIT* (traduz durante a execução), *interpretador*, *HLE* (reimplementa o sistema do console em alto nível, sem BIOS), *LLE* (emula o hardware ou roda o firmware real).
- **Caminho** diz como o Reforgeon pode usar o projeto: *dependência* (crate ou biblioteca ligada), *processo* (executado à parte, sem ligar código), *oráculo* (comparar comportamento), *estudo* (ler a arquitetura e reimplementar) ou *nenhum*.
- Estrelas e datas são fotografia do dia da consulta. Alegações de compatibilidade dos autores não foram reproduzidas.
- Nada aqui é parecer jurídico.

## 2. Recompiladores estáticos

### 2.1 PS2

| Projeto | Licença | Linguagem | Último push | Alvos | O que aproveitar | Caminho |
| --- | --- | --- | --- | --- | --- | --- |
| [exoteric33/ps2-native-recomp](https://github.com/exoteric33/ps2-native-recomp) | MIT | C++, Python, WGSL | 2026-11-28, release `v0.0.5` | Windows e Linux; macOS com mantenedor próprio (README) | É o engine atual. Tradução do EE para C++, kernel HLE sem BIOS, IOP por interpretador, VU1 gravada e traduzida, GS em compute via wgpu-native, SDL2 | Processo hoje; importação como código próprio em discussão (ADR-0014) |
| [snuri00/ps2-web-recomp](https://github.com/snuri00/ps2-web-recomp) | MIT | C++ | 2026-11-12 | Navegador (Wasm), nativo | Origem do engine atual; notas de desenho | Estudo |
| [ran-j/PS2Recomp](https://github.com/ran-j/PS2Recomp) | GPL-3.0 | C++ | 2026-11-24 | Windows, Linux, **Android** (diretório `android/` com Gradle, NDK e CMake) | Prova de que o empacotamento em APK funciona; modelo de TOML por jogo. Exige trabalho manual por título | Estudo restrito (GPL) |
| [plaught-armor/ps-recomp](https://github.com/plaught-armor/ps-recomp) | GPL-3.0 | Odin | 2026-11-23 | Desktop | PS1 e PS2 no mesmo recompilador; IOP em HLE por padrão | Estudo restrito |
| [luisbraganca/ps2n](https://github.com/luisbraganca/ps2n) | GPL-3.0 | C++ | 2026-11-28 | Desktop | Código estático dentro do núcleo do PCSX2; o autor relata que não fica mais rápido | Nenhum |

### 2.2 PSP

| Projeto | Licença | Linguagem | Último push | Alvos | O que aproveitar | Caminho |
| --- | --- | --- | --- | --- | --- | --- |
| [sp00nznet/psprecomp](https://github.com/sp00nznet/psprecomp) | MIT | C11 | 2026-11-21 | "qualquer compilador moderno"; renderer atrás de interface | Análise de Allegrex, geração de C, VFPU, memória, HLE; fronteira MIT rígida, emuladores só como oráculo | Estudo; candidato a base permissiva |
| [jessicanataliagta/PSPRecomp](https://github.com/jessicanataliagta/PSPRecomp) | MIT | C++20 | 2026-08-28, sem release | Windows com DirectX 12 (perfil VCS) | Separação entre framework e perfil por jogo; regras de proveniência escritas | Estudo. Parado há três meses e exige perfil por jogo |
| [Jstar269/Nakagawa-Recomp](https://github.com/Jstar269/Nakagawa-Recomp) | GPL-3.0-or-later | C | 2026-11-28, tag `v0.0.3` | Windows 11 x64 | **Mesmo produto que o Reforgeon, para PSP**: arrastar a ISO, construir, jogar. Um jogo jogável. Demos próprias sem arquivo de jogo, política de IA declarada | Estudo restrito; possível engine em processo se a licença do projeto permitir |
| [wizardengineer/psprecomp](https://github.com/wizardengineer/psprecomp) | GPL-2.0 | Rust (pipeline) e C++17 (runtime) | 2026-10-02 | Desktop, SDL2 e OpenGL 3.3 | **Pipeline em Rust com IR tipada**, análise com Ghidra headless, tabela de despacho por endereço, GE para OpenGL. Um jogo verificado (Patapon) | Estudo restrito |
| [sal063/PSP-recompilation-project](https://github.com/sal063/PSP-recompilation-project) | GPL-2.0-or-later (arquivo) | C, Python | 2026-06-14 | SDL3 e Vulkan | Primeiro do gênero; HLE portado do PPSSPP | Estudo restrito |
| [anthonyhfm/psprism](https://github.com/anthonyhfm/psprism) | GPL-3.0 | C++ | 2026-09-04 | Desktop | Validação contra o PPSSPP | Nenhum |

### 2.3 Outros consoles

| Projeto | Console | Licença | Último push | Observação | Caminho |
| --- | --- | --- | --- | --- | --- |
| [N64Recomp/N64Recomp](https://github.com/N64Recomp/N64Recomp) | N64 | MIT | 2026-11-03 | Uma função C por função MIPS; depende de símbolos de projetos de decompilação | Estudo |
| [N64Recomp/N64ModernRuntime](https://github.com/N64Recomp/N64ModernRuntime) | N64 | GPL-3.0 | 2026-11-03 | `ultramodern` e `librecomp`: reimplementação da libultra, o modelo de fronteira HLE mais limpo que existe | Estudo restrito |
| [rt64/rt64](https://github.com/rt64/rt64) | N64 | MIT | 2026-11-05 | Renderer moderno (Direct3D 12, Vulkan, Metal) | Estudo |
| [Zelda64Recomp/Zelda64Recomp](https://github.com/Zelda64Recomp/Zelda64Recomp) | N64 | GPL-3.0 | 2026-09-25, `v1.2.2` | Port por jogo com sistema de mods | Estudo restrito |
| [hedge-dev/XenonRecomp](https://github.com/hedge-dev/XenonRecomp) | Xbox 360 | MIT | 2025-08-04 | PowerPC para C++; tabelas de salto por padrão e TOML; sem runtime | Estudo |
| [hedge-dev/XenosRecomp](https://github.com/hedge-dev/XenosRecomp) | Xbox 360 | MIT | 2026-11-14 | Shaders do Xenos para HLSL | Estudo |
| [hedge-dev/UnleashedRecomp](https://github.com/hedge-dev/UnleashedRecomp) | Xbox 360 | GPL-3.0 | 2026-11-28, `v1.0.3` | Port completo de um jogo; referência de produto acabado | Estudo restrito |
| [rexglue/rexglue-sdk](https://github.com/rexglue/rexglue-sdk) | Xbox 360 | BSD-3-Clause com partes do Xenia (arquivo) | 2026-11-28, `v0.12.0` | Recompilação mais runtime derivado do Xenia, licença permissiva | Estudo |
| [RetroPortingToolKit/psxrecomp](https://github.com/RetroPortingToolKit/psxrecomp) | PS1 | **PolyForm Noncommercial 1.0.0** (arquivo) | 2026-11-28 | Três camadas (estático, overlay compilado ao ser visto, interpretador) e trilho de conformidade com testes fixados | Só ideias; licença impede reuso |
| [Cor3Duo/kirikae](https://github.com/Cor3Duo/kirikae) | outro console (fora de escopo) | Apache-2.0 (API); README declara MIT OR Apache-2.0 | 2026-11-07 | **Recompilador estático em Rust sobre Cranelift**, Vulkan 1.3, Windows e Linux x64 | Estudo só da técnica: referência para um back-end em Rust |
| [sp00nznet/ps3recomp](https://github.com/sp00nznet/ps3recomp), [xboxrecomp](https://github.com/sp00nznet/xboxrecomp), [gcrecomp](https://github.com/sp00nznet/gcrecomp), [vitarecomp](https://github.com/sp00nznet/vitarecomp) | PS3, Xbox, GameCube, Vita | MIT | 2026-11-22, 2026-11-20, 2026-08-21, 2026-08-20 | Família de toolkits do mesmo autor, todos MIT; maturidade muito desigual | Estudo quando o console entrar no roadmap |
| [BlackLineInteractive/NWiiRecomp](https://github.com/BlackLineInteractive/NWiiRecomp) | Wii | MIT modificada com restrição comercial (arquivo) | Arquivado em 2026-08 | Licença não livre e projeto encerrado | Nenhum |
| [wie-project/PS4Recomp](https://github.com/wie-project/PS4Recomp), [keklick1337/rps5e](https://github.com/keklick1337/rps5e), [xcl-dev/xcl](https://github.com/xcl-dev/xcl) | PS4, PS5, Xbox Series | GPL-2.0, GPL-2.0, GPL-3.0 | 2026-11 | Consoles recentes ou em comercialização; pesquisa experimental | Fora de escopo |

## 3. Emuladores

A coluna "CPU" foi conferida na árvore de fontes de cada repositório (nomes de diretórios e arquivos), não só no README.

| Projeto | Console | Licença | Versão ou push | CPU | Sistema | Hosts | O que aproveitar | Caminho |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [PCSX2/pcsx2](https://github.com/PCSX2/pcsx2) | PS2 | GPL-3.0-or-later | `v2.8.2` | JIT só x86-64; interpretador | LLE, exige BIOS | Windows, Linux, macOS | Comportamento de referência; renderers DX11, DX12, Vulkan, Metal, OpenGL e software; protocolo PINE | Oráculo. Porte só com licença GPL decidida |
| [ARMSX2/ARMSX2](https://github.com/ARMSX2/ARMSX2) | PS2 | GPL-3.0 | 2026-11-28 | Fork do PCSX2 com JIT ARM64 para EE, IOP e VUs | LLE, exige BIOS | Android, iOS, macOS, Windows e Linux em ARM64 | Mostra que PS2 em ARM64 com desempenho é viável; referência de ponto flutuante exato em ARM | Estudo restrito |
| [jpd002/Play-](https://github.com/jpd002/Play-) | PS2 | BSD-2-Clause (arquivo) | tag `0.77`, push 2026-10-26 | JIT próprio (submódulo CodeGen) | **HLE, sem BIOS** | Windows, macOS, Linux, **Android**, iOS, navegador | A única base de PS2 madura e permissiva: kernel HLE, módulos do IOP em HLE, GS, SPU2, IPU | Estudo; porte permitido com aviso BSD |
| [hrydgard/ppsspp](https://github.com/hrydgard/ppsspp) | PSP | GPL-2.0-or-later (README) | `v1.20.4` | JIT ARM, ARM64, x86, RISC-V, LoongArch; IR própria com interpretador | **HLE, sem BIOS** | Windows, Linux, macOS, Android, iOS e outros | Anos de HLE do firmware (`sce*`), renderers Vulkan, D3D11, GLES, Metal e software; modo headless para testes | Oráculo. Porte só com licença GPL decidida |
| [dolphin-emu/dolphin](https://github.com/dolphin-emu/dolphin) | GameCube, Wii | GPL-2.0-or-later, conjunto compatível com GPLv3 (arquivo) | push 2026-11-28 | JIT x86-64 e ARM64; interpretador com cache | HLE e LLE | Windows, Linux, macOS, Android | Referência de engenharia multiplataforma e de testes (FifoCI) | Oráculo |
| [RPCS3/rpcs3](https://github.com/RPCS3/rpcs3) | PS3 | GPL-2.0 | `v0.0.43` | Recompiladores LLVM para PPU e SPU com cache em disco | HLE e LLE | Windows, Linux, macOS, FreeBSD | **Precedente de "compilar antes com LLVM embutido e guardar em cache", sem compilador do sistema** | Estudo restrito |
| [Vita3K/Vita3K](https://github.com/Vita3K/Vita3K) | PS Vita | GPL-2.0 | contínuo | JIT ARM (dynarmic) | HLE | Windows, Linux, macOS, Android | HLE de um sistema Sony moderno | Fora de escopo |
| [shadps4-emu/shadPS4](https://github.com/shadps4-emu/shadPS4) | PS4 | GPL-2.0 | `v0.21.0` | Executa x86-64 direto | HLE | Windows, Linux, macOS (sem Intel) | Modelo "execução direta mais tradução de APIs" | Fora de escopo |
| [stenzek/duckstation](https://github.com/stenzek/duckstation) | PS1 | **CC BY-NC-ND 4.0** (arquivo) | push 2026-11-28 | JIT e interpretador | LLE | Desktop, Android | Nada reutilizável: a licença proíbe derivados | Só oráculo executado à parte |
| [pcsx-redux/pcsx-redux](https://github.com/pcsx-redux/pcsx-redux) | PS1 | GPL-2.0 | 2026-11-28 | JIT e interpretador | LLE e BIOS aberta | Desktop | Ferramentas de depuração de PS1 | Fora de escopo |
| [xemu-project/xemu](https://github.com/xemu-project/xemu) | Xbox | GPL-2.0 (QEMU) | `v0.8.139` | TCG do QEMU | LLE | Windows, Linux, macOS | Nada direto | Fora de escopo |
| [xenia-canary/xenia-canary](https://github.com/xenia-canary/xenia-canary) | Xbox 360 | BSD-3-Clause (arquivo do Xenia) | 2026-11-28 | JIT x64; back-end `a64` na árvore | HLE | Windows; Linux em andamento | Kernel HLE do 360 com licença permissiva | Estudo quando o console entrar |
| [cemu-project/Cemu](https://github.com/cemu-project/Cemu) | Wii U | MPL-2.0 | `v2.6` | Recompilador com back-ends x64 e AArch64 | HLE | Windows, Linux, macOS (experimental) | Estrutura de recompilador com IR intermediária (`IML`) | Fora de escopo |
| [melonDS-emu/melonDS](https://github.com/melonDS-emu/melonDS) | DS | GPL-3.0 | `1.1` | JIT x64 e ARM64 | LLE | Desktop | — | Fora de escopo |
| [flyinghead/flycast](https://github.com/flyinghead/flycast) | Dreamcast | GPL-2.0 | `v2.7` | Recompiladores x64, x86, ARM e ARM64 | HLE e LLE | Windows, Linux, macOS, Android | — | Fora de escopo |
| [mgba-emu/mgba](https://github.com/mgba-emu/mgba), [azahar-emu/azahar](https://github.com/azahar-emu/azahar), [ares-emulator/ares](https://github.com/ares-emulator/ares) | GBA, 3DS, vários | MPL-2.0, GPL-3.0, ISC (arquivo) | 2026-11 | Variado | Variado | Desktop e móvel | ares: multi-sistema com licença permissiva | Fora de escopo |

### 3.1 Emuladores e recompiladores escritos em Rust

| Projeto | Console | Licença | Último push | Observação |
| --- | --- | --- | --- | --- |
| [Cor3Duo/kirikae](https://github.com/Cor3Duo/kirikae) | outro console (fora de escopo) | Apache-2.0 | 2026-11-07 | Estático sobre Cranelift; 110 estrelas |
| [gopher64/gopher64](https://github.com/gopher64/gopher64) | N64 | GPL-3.0 | 2026-11-28, `v1.2.4` | Emulador completo em Rust, ativo, 1,4 mil estrelas; usa SDL3 |
| [kelpsyberry/dust](https://github.com/kelpsyberry/dust) | DS | GPL-3.0 | 2026-02-03 | Emulador em Rust com versão web |
| [yuias/PS2e](https://github.com/yuias/PS2e) | PS2 | MIT | 2026-11-27 | Autor único, 1 estrela, exige BIOS, precisão não verificada |
| [xcl-dev/xcl](https://github.com/xcl-dev/xcl) | Xbox Series | GPL-3.0 | 2026-11-28 | Execução direta de x64; 8,8 mil estrelas |
| [keklick1337/rps5e](https://github.com/keklick1337/rps5e) | PS5 | GPL-2.0 | 2026-11-27 | Pesquisa |
| [simias/rustation](https://github.com/simias/rustation), [KieronJ/rpsx](https://github.com/KieronJ/rpsx) | PS1 | não classificada, MIT | 2026-06, 2024-01 | Pequenos; referência de estrutura |
| [ruffle-rs/ruffle](https://github.com/ruffle-rs/ruffle) | Flash | MIT OR Apache-2.0 (arquivo) | 2026-11-28 | Não é console, mas é o maior runtime de preservação em Rust com wgpu: referência de engenharia |

Conclusão: **não existe emulador nem recompilador de PS2 ou PSP em Rust que sirva de base**. A busca por "psp emulator" em Rust devolveu dois repositórios com até 3 estrelas. Um runtime em Rust para esses consoles é escrita nova a partir de especificação e de fontes permissivas.

## 4. Decodificação, lifting e geração de código

| Projeto | Licença | Versão ou push | O que é | Serve para | Caminho |
| --- | --- | --- | --- | --- | --- |
| [Decompollaborate/rabbitizer](https://github.com/Decompollaborate/rabbitizer) | MIT | `1.16.2` | Decodificador MIPS em C com bindings Rust; cobre R3000 GTE (PS1), **R4000 Allegrex (PSP)** e **R5900 (PS2)** | Oráculo independente para um decodificador próprio em Rust; resolve o bloqueio B-7 do roadmap | Dependência de desenvolvimento (precisa de aprovação) ou estudo |
| [bytecodealliance/wasmtime](https://github.com/bytecodealliance/wasmtime) (Cranelift) | Apache-2.0 com exceção LLVM | `v51.0.0` | Gerador de código em Rust para x86-64 e ARM64 | Back-end sem compilador C++ na máquina do usuário; emite objeto relocável ou código em memória | Dependência candidata (spike S2 do projeto) |
| [llvm/llvm-project](https://github.com/llvm/llvm-project) | Apache-2.0 com exceção LLVM | `llvmorg-23.1.6` | Compilador | Caminho "emitir C e compilar com clang", que é o do engine atual | Ferramenta baixada |
| [icicle-emu/icicle-emu](https://github.com/icicle-emu/icicle-emu) | Apache-2.0 | 2026-11-23 | Emulador em Rust com runtime próprio de SLEIGH (parsing, compilação e uso das especificações do Ghidra); MIT OR Apache-2.0 pelo README | Prova de que SLEIGH pode alimentar um tradutor em Rust | Estudo |
| [NationalSecurityAgency/ghidra](https://github.com/NationalSecurityAgency/ghidra) | Apache-2.0 | `12.2` | Engenharia reversa; SLEIGH descreve a semântica de dezenas de CPUs | Análise headless de executáveis (limites de função, tabelas de salto) | Ferramenta de desenvolvimento |
| [lifting-bits/sleigh](https://github.com/lifting-bits/sleigh) | Apache-2.0 | 2026-11-23 | SLEIGH como biblioteca separada do Ghidra | Idem, sem a JVM | Estudo |
| [rbran/sleigh-rs](https://github.com/rbran/sleigh-rs) | MIT | 2024-12-29 | Leitor de SLEIGH em Rust | Parado há dois anos | Nenhum |
| [lifting-bits/remill](https://github.com/lifting-bits/remill) | Apache-2.0 | `v6.0.1` | Lifter de x86 e ARM para LLVM IR | Não cobre MIPS; relevante só para consoles ARM e x86 | Estudo futuro |
| [aengelke/rellume](https://github.com/aengelke/rellume) e [instrew](https://github.com/aengelke/instrew) | LGPL-2.1 | 2026-09-10 | Lifter de x86-64 para LLVM IR e tradutor binário | Idem; sem MIPS | Nenhum |
| [revng/revng](https://github.com/revng/revng) | GPL-2.0 | 2026-11-27 | Tradução binária estática via QEMU e LLVM | Literatura | Nenhum |
| [capstone-engine/capstone](https://github.com/capstone-engine/capstone) | BSD-3-Clause (arquivo) | `6.0.0-Alpha11` | Disassembler multi-arquitetura | A última versão é alfa; não cobre extensões de console | Nenhum |
| [FEX-Emu/FEX](https://github.com/FEX-Emu/FEX), [ptitSeb/box64](https://github.com/ptitSeb/box64) | MIT | 2026-11 | Tradução dinâmica x86 para ARM64 | Só para consoles x86 | Fora de escopo |

Leitura: **lifters genéricos não resolvem MIPS de console.** Remill, Rellume e Instrew não têm MIPS. SLEIGH tem (inclusive R5900, pela extensão `ghidra-emotionengine-reloaded`), mas gera uma IR de análise, não código rápido. Todos os recompiladores de console que funcionam escreveram o próprio decodificador e emitem C ou C++.

## 5. Gráficos, áudio, janela e input

| Projeto | Licença | Versão | Hosts | Serve para | Caminho |
| --- | --- | --- | --- | --- | --- |
| [gfx-rs/wgpu](https://github.com/gfx-rs/wgpu) | MIT OR Apache-2.0 | `v30.0.2` | Vulkan (Windows, Linux, Android), Metal (macOS, iOS), Direct3D 12, GLES como melhor esforço | Renderer próprio em Rust com um só código para os quatro sistemas | Dependência candidata |
| [gfx-rs/wgpu-native](https://github.com/gfx-rs/wgpu-native) | MIT OR Apache-2.0 | push 2026-10-26 | Os mesmos, por API C | Já é o que o engine atual usa (fixado em `v29.0.1.1`) | Já em uso pelo engine |
| [ash-rs/ash](https://github.com/ash-rs/ash) | MIT OR Apache-2.0 | push 2026-11-24 | Vulkan cru | Quando a abstração do wgpu não bastar (por exemplo, emulação exata de GS) | Reserva |
| [KhronosGroup/MoltenVK](https://github.com/KhronosGroup/MoltenVK) | Apache-2.0 | `v1.4.2` | Vulkan 1.4 sobre Metal, "not fully compliant" (README) | Só se o renderer for Vulkan puro; com wgpu não é necessário | Reserva |
| [Arntzen-Software/parallel-gs](https://github.com/Arntzen-Software/parallel-gs) | LGPL-3.0 | push 2026-10-05 | Vulkan compute | GS de PS2 de alta precisão por API de nível GIF | Avaliar; LGPL exige ADR |
| [libsdl-org/SDL](https://github.com/libsdl-org/SDL) | Zlib | `3.4.20` | Todos; Android a partir da API 21 | Janela, input, gamepad e áudio. O engine atual usa SDL2 | Já em uso pelo engine; exceção C justificável |
| [RustAudio/cpal](https://github.com/RustAudio/cpal) | Apache-2.0 | `v0.18.2` | Todos, inclusive Android | Saída de áudio em Rust puro | Dependência candidata |
| [google/oboe](https://github.com/google/oboe) | Apache-2.0 | `1.11.2` | Android | Áudio de baixa latência no Android | Reserva |
| [rust-windowing/winit](https://github.com/rust-windowing/winit) | Apache-2.0 | `v0.30.13` | Todos | Janela do jogo em Rust, se o runtime sair do SDL | Reserva |
| [bbqsrc/cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [rust-mobile/android-activity](https://github.com/rust-mobile/android-activity) | Apache-2.0 e MIT OR Apache-2.0 | `v4.1.2`, `0.6.1` | Android | Compilar crates para Android e integrar ao ciclo de vida do app | Ferramentas |

## 6. SDKs, firmware aberto e suítes de teste

| Projeto | Console | Licença | Serve para | Restrição |
| --- | --- | --- | --- | --- |
| [pspdev/pspsdk](https://github.com/pspdev/pspsdk) | PSP | BSD-3-Clause (arquivo) | Cabeçalhos, NIDs, exemplos; construir fixtures próprias | Nenhuma além do aviso |
| [uofw/uofw](https://github.com/uofw/uofw) | PSP | Estilo MIT (arquivo `COPYING`) | Engenharia reversa do kernel e do hardware do PSP, com firmware livre: comportamento dos módulos | Derivado de engenharia reversa de firmware proprietário; usar como especificação de comportamento |
| [overdrivenpotato/rust-psp](https://github.com/overdrivenpotato/rust-psp) | PSP | MIT (arquivo) | SDK de PSP em Rust: tabelas de `sce*` já tipadas; escrever programas de teste em Rust | — |
| [hrydgard/pspautotests](https://github.com/hrydgard/pspautotests) | PSP | **Sem licença** (o arquivo diz "TO FILL WITH THE LEAST RESTRICTIVE COMPATIBLE LICENSE") | Testes de comportamento com saída esperada de hardware real | Uso local apenas; não copiar nem redistribuir |
| [ps2dev/ps2sdk](https://github.com/ps2dev/ps2sdk) | PS2 | AFL-2.0 (arquivo) | Interfaces do kernel e do IOP; fixtures | AFL é listada como incompatível com GPL pela FSF: nunca copiar código |
| [unknownbrackets/ps2autotests](https://github.com/unknownbrackets/ps2autotests) | PS2 | ISC | Testes de CPU, FPU, VU, DMA, GS | Parado desde 2019 |
| [JaCzekanski/ps1-tests](https://github.com/JaCzekanski/ps1-tests) | PS1 | MIT | Testes de conformidade | Parado desde 2023 |
| [rtissera/libchdr](https://github.com/rtissera/libchdr) | — | BSD-3-Clause | Formato CHD | O projeto já usa a crate `chd` |
| [unknownbrackets/maxcso](https://github.com/unknownbrackets/maxcso) | PSP | ISC | Referência do formato CSO e ZSO | — |

## 7. Clones locais recomendados

Critério: serve a PS2, a PSP ou à infraestrutura comum, e é pequeno o bastante para a máquina (36 GB livres). "Tamanho" é o valor da API do GitHub para o repositório completo; um clone `--depth 1` costuma ficar entre um terço e dois terços disso.

### 7.1 Já clonados (15, 201 MB em disco)

`kirikae`, `N64Recomp`, `Play-`, `ps2autotests`, `PS2e`, `ps2-native-recomp`, `ps2sdk`, `ps2-web-recomp`, `skills`, `XenonRecomp` (permissivos); `gh3-decomp`, `GHClassic`, `parallel-gs`, `pcsx2` (checkout esparso), `PS2Recomp` (copyleft).

### 7.2 A clonar: permissivos

| Repositório | Licença | Tamanho (API) | Motivo |
| --- | --- | --- | --- |
| `sp00nznet/psprecomp` | MIT | 0,7 MB | Base permissiva de PSP: análise, geração de C, VFPU, HLE |
| `jessicanataliagta/PSPRecomp` | MIT | 68 MB | Framework e perfil por jogo; regras de proveniência |
| `pspdev/pspsdk` | BSD-3-Clause | 16 MB | Cabeçalhos e NIDs do firmware; fixtures |
| `uofw/uofw` | MIT | 23 MB | Comportamento dos módulos do kernel do PSP |
| `overdrivenpotato/rust-psp` | MIT | 8 MB | Tabelas de `sce*` em Rust; fixtures em Rust |
| `Decompollaborate/rabbitizer` | MIT | 7,5 MB | Decodificador de referência para Allegrex e R5900 |
| `icicle-emu/icicle-emu` | MIT OR Apache-2.0 | 1 MB | Runtime de SLEIGH em Rust |
| `rt64/rt64` | MIT | 2 MB | Arquitetura de renderer multi-API |
| `hedge-dev/XenosRecomp` | MIT | 0,1 MB | Tradução de shaders |
| `rexglue/rexglue-sdk` | BSD-3-Clause | 39 MB | SDK de recomp com runtime permissivo |
| `gfx-rs/wgpu-native` | MIT OR Apache-2.0 | 3 MB | API C usada pelo engine; alvos Android |
| `unknownbrackets/maxcso` | ISC | 22 MB | Formatos CSO e ZSO |

### 7.3 A clonar: copyleft ou restritos (leitura só para teste, oráculo e auditoria)

| Repositório | Licença | Tamanho (API) | Motivo |
| --- | --- | --- | --- |
| `hrydgard/ppsspp` | GPL-2.0-or-later | 389 MB; checkout esparso estimado em 60 MB | Oráculo de PSP e referência de HLE. Esparso: `Core/`, `GPU/`, `Common/`, `headless/`, `android/` |
| `hrydgard/pspautotests` | sem licença | 73 MB | Testes com saída esperada de hardware |
| `Jstar269/Nakagawa-Recomp` | GPL-3.0-or-later | 84 MB | Produto análogo para PSP |
| `wizardengineer/psprecomp` | GPL-2.0 | 1,2 MB | Pipeline em Rust com IR tipada |
| `sal063/PSP-recompilation-project` | GPL-2.0-or-later | 5,7 MB | Runtime SDL3 e Vulkan |
| `N64Recomp/N64ModernRuntime` | GPL-3.0 | 0,7 MB | Modelo de runtime e fronteira HLE |
| `hedge-dev/UnleashedRecomp` | GPL-3.0 | 3,6 MB | Port acabado: instalador, mods, opções |
| `gopher64/gopher64` | GPL-3.0 | 11 MB | Emulador em Rust maduro: organização de crates, vídeo e áudio |
| `ARMSX2/ARMSX2` | GPL-3.0 | 583 MB; checkout esparso estimado em 40 MB | JIT ARM64 de R5900. Esparso: `pcsx2/arm64/` e documentação |
| `aengelke/rellume` | LGPL-2.1 | 1 MB | Desenho de lifter para LLVM IR |

Resultado medido: estes 22 clones ocuparam 867 MB, acima da estimativa inicial de 350 a 500 MB. O valor da API é o do repositório compactado; a árvore de trabalho de `pspautotests` (249 MB), `rexglue-sdk` (183 MB), `Nakagawa-Recomp` (158 MB) e `PSPRecomp` (134 MB) é bem maior. Os dois checkouts esparsos ficaram em 28 MB (PPSSPP) e 11 MB (ARMSX2).

### 7.4 Clonados a pedido do mantenedor: Nintendo, Xbox, PS3 e PS4

| Repositório | Console | Licença | Em disco | Pasta |
| --- | --- | --- | --- | --- |
| `dolphin-emu/dolphin` (esparso: `Source/Core/{Core,VideoCommon,Common}`) | GameCube, Wii | GPL-2.0-or-later | 17 MB | copyleft |
| `Zelda64Recomp/Zelda64Recomp` | N64 | GPL-3.0 | 20 MB | copyleft |
| `ares-emulator/ares` (esparso: N64, PS1, componentes) | vários | ISC | 17 MB | permissive |
| `cemu-project/Cemu` | Wii U | MPL-2.0 | 71 MB | copyleft |
| `melonDS-emu/melonDS` | DS | GPL-3.0 | 18 MB | copyleft |
| `mgba-emu/mgba` | GBA | MPL-2.0 | 97 MB | copyleft |
| `azahar-emu/azahar` | 3DS | GPL-3.0 | 52 MB | copyleft |
| `sp00nznet/gcrecomp` | GameCube | MIT | 1 MB | permissive |
| `xemu-project/xemu` (esparso: `hw/xbox`, `ui`) | Xbox | GPL-2.0 | 11 MB | copyleft |
| `xenia-canary/xenia-canary` | Xbox 360 | BSD-3-Clause | 103 MB | permissive |
| `sp00nznet/xboxrecomp` | Xbox | MIT | 11 MB | permissive |
| `RPCS3/rpcs3` (esparso: `rpcs3/Emu`) | PS3 | GPL-2.0 | 25 MB | copyleft |
| `sp00nznet/ps3recomp` | PS3 | MIT | 24 MB | permissive |
| `shadps4-emu/shadPS4` | PS4 | GPL-2.0 | 97 MB | copyleft |
| `wie-project/PS4Recomp` | PS4 | GPL-2.0 | 39 MB | copyleft |

MPL-2.0 é copyleft por arquivo; Cemu e mGBA ficam em `copyleft/` por prudência. Total de `references/` depois dos três lotes: 52 clones, 1,67 GB.

### 7.5 Não clonados

- **Só quando o console entrar no roadmap:** Vita3K e flycast.
- **Fora de propósito:** recomps e emuladores de consoles ainda à venda (ver `02-tradeoffs.md`, seção 6.2).
- **Não clonar:** DuckStation, `psxrecomp` e NWiiRecomp, pelas licenças.
- **Desnecessário:** wgpu, SDL, wasmtime, LLVM e Ghidra entram como crates ou binários fixados; a documentação online basta.

## 8. Não verificado

- Arquivos de licença individuais dentro de cada repositório e de seus submódulos.
- Qualquer alegação de compatibilidade ou desempenho dos autores.
- Se os back-ends listados por nome de diretório estão completos e ativos em cada emulador.
- O suporte do wgpu-native a Android em builds prontos (a tabela de back-ends veio do README do wgpu).
- Texto oficial da Apple sobre JIT e notarização: as páginas não puderam ser lidas; ver `01-viabilidade-por-plataforma.md`.
