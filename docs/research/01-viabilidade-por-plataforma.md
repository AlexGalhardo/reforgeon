# Viabilidade por console e por plataforma de destino (2026-11-28)

## Resumo

- **PS2 e PSP são os dois consoles em que a proposta do Reforgeon ("solte o disco, construa, jogue") é viável hoje**, com ressalvas. Para todos os outros, ou o caminho exige trabalho manual por jogo, ou a base técnica é imatura, ou o risco jurídico é alto.
- **O sistema de destino pesa mais que o console.** Windows e Linux são os alvos baratos; macOS custa assinatura, notarização e uma dependência das ferramentas da Apple; Android muda o modelo inteiro, porque o aparelho não pode compilar nem executar código gerado nele.
- **Nenhum caminho é recompilação estática pura.** Em todos, a CPU principal é traduzida antes e o resto do console (GPU, áudio, coprocessadores, sistema) é emulado em runtime, com um interpretador de reserva para o código que a análise não achou.
- **PSP é mais simples que PS2 e melhor candidato a Android**, mas todo executável de PSP é cifrado: o projeto precisa decidir como o usuário fornece as chaves, porque distribuí-las fere a regra de legalidade.
- **Para PS2 em Android, o obstáculo é o GS, não a CPU**: o renderer atual usa compute shaders pesados, e o engine compila código novo durante o jogo, o que o Android não permite.
- Esforço estimado em quatro faixas: **P** (dias), **M** (semanas), **G** (um a três meses), **GG** (mais de três meses ou resultado incerto). São estimativas de ordem de grandeza para uma equipe de agentes com um revisor humano, não compromissos.

## 1. Conceitos que a matriz usa

### 1.1 O que a recompilação estática resolve e o que não resolve

Um emulador com JIT traduz o código do jogo **enquanto ele roda**: a cada bloco novo, gera código nativo e guarda em cache. Um recompilador estático faz essa tradução **antes**, uma vez, e entrega um programa nativo. O ganho é não precisar de tradutor em runtime, poder otimizar com um compilador completo e permitir mods no nível de função.

Três problemas impedem que isso seja completo:

1. **Descoberta de código.** Num executável sem símbolos, não se sabe onde cada função começa nem o que é código e o que é dado. A análise segue chamadas e saltos a partir do ponto de entrada, mas saltos indiretos (`jr`, tabelas de `switch`, ponteiros de função, métodos virtuais) têm destino que só se conhece em execução.
2. **Código que aparece depois.** Jogos carregam módulos do disco (overlays, IRX no PS2, PRX no PSP), descomprimem código na memória ou geram código. Nada disso estava no executável analisado.
3. **O resto do console.** A CPU principal é uma parte pequena. GPU, chips de som, coprocessadores vetoriais e o sistema operacional precisam existir no programa final.

Por isso todo recompilador que roda jogos comerciais é **híbrido**: código traduzido antes, mais uma tabela de despacho por endereço para saltos indiretos, mais um **fallback** (interpretador, ou tradução no momento) para o que não foi achado. O valor que o projeto reporta como `fallback_fraction` mede quanto do código executado veio desse fallback.

### 1.2 HLE e LLE

- **LLE** (baixo nível) emula o hardware e roda o firmware real: fiel, mas exige BIOS e é lento.
- **HLE** (alto nível) reimplementa as chamadas do sistema direto em código nativo. Não exige BIOS, o que combina com a regra de não distribuir firmware, mas cada chamada mal implementada vira um bug de compatibilidade.

Quanto mais o console expõe uma fronteira de **biblioteca** (N64 com libultra, PSP com `sce*`), mais barato é o HLE. O PS2 expõe hardware (registradores do GS, DMA, VIF) e um segundo processador com drivers do próprio jogo, o que o torna o mais caro dos três.

### 1.3 O que muda quando o host é ARM

- **Ordem dos bytes.** MIPS de PS2 e PSP e os hosts x86-64 e ARM64 são little-endian. PowerPC (GameCube, Wii, Xbox 360, PS3) é big-endian: cada leitura e escrita de memória precisa inverter bytes.
- **Ponto flutuante.** A FPU do PS2 não segue IEEE 754 (sem infinito nem denormais). Reproduzir isso em ARM64 exige cuidado próprio, diferente do de x86 (propagação de NaN, FMA, conversão para inteiro). O engine atual tem código vetorial escrito com instruções SSE de x86 em seis arquivos do runtime [verificado por busca no clone fixado]; em ARM cada um precisa de um caminho equivalente, conferido contra uma referência escalar.
- **Tamanho de página.** Consoles usam páginas de 4 KB; Apple Silicon e os Androids novos usam 16 KB. Truques de espelhamento de memória por `mmap` precisam respeitar isso [inferência de conhecimento geral; o requisito de 16 KB no Android está verificado na seção 2.4].
- **Código gerado em runtime.** macOS em Apple Silicon e Android restringem memória ao mesmo tempo gravável e executável (seções 2.3 e 2.4).

## 2. O que cada plataforma de destino exige

Esta parte vale para qualquer console. A matriz da seção 3 só acrescenta o que é específico.

### 2.1 Windows x64

- **Toolchain:** já resolvida. O `prepare` baixa llvm-mingw, CMake, Ninja, Python e o resto, fixados por SHA-256, sem instalar nada no sistema.
- **Gráficos:** Direct3D 12 ou Vulkan via wgpu.
- **Assinatura:** os binários do projeto saem sem assinatura (ADR-0011). Jogos compilados na máquina do usuário não passam pelo SmartScreen por não terem sido baixados [inferência].
- **Rust:** `x86_64-pc-windows-msvc` é Tier 1 ([tabela de plataformas do rustc](https://doc.rust-lang.org/rustc/platform-support.html)).
- **Pendências:** job objects e limites de memória para os processos filhos (bloqueio B-6).

### 2.2 Linux x64 e ARM64

- **Toolchain:** clang, lld, CMake e Ninja. Dá para fixar arquivos por hash como no Windows, ou usar os do sistema. Fixar é mais previsível e é o que a arquitetura já sabe fazer.
- **Gráficos:** Vulkan. Driver é responsabilidade do usuário.
- **Empacotamento:** arquivo `tar.gz` portátil (já existe para o launcher, glibc 2.35 como base). AppImage ou Flatpak são decisões posteriores.
- **Assinatura:** nenhuma.
- **Rust:** `x86_64-unknown-linux-gnu` e `aarch64-unknown-linux-gnu` são Tier 1.
- **Retorno:** o Steam Deck é Linux x64. O autor do engine atual declara que Linux "already works; it needs testing there" [alegação, README].

### 2.3 macOS (Apple Silicon primeiro)

- **Toolchain:** o linker e o SDK da Apple vêm das Command Line Tools do Xcode, que o usuário instala; o projeto não pode redistribuir o SDK [inferência; os termos não foram lidos]. Clang, CMake e Ninja podem ser fixados.
- **Gráficos:** Metal via wgpu. MoltenVK só seria necessário com um renderer Vulkan puro, e o próprio projeto se declara "not fully compliant" ([README](https://github.com/KhronosGroup/MoltenVK)).
- **Assinatura do launcher:** para o Gatekeeper não bloquear um app baixado, a Apple exige assinatura Developer ID e notarização: "By default, macOS Catalina and later also requires software to be notarized" ([suporte da Apple, publicado em 2026-05-27](https://support.apple.com/en-us/102445)). O programa de desenvolvedor custa US$ 99 por ano ([Apple Developer Program](https://developer.apple.com/programs/)). Hoje o pacote é ad hoc e não notarizado.
- **Jogos compilados localmente:** não são baixados, logo não recebem o atributo de quarentena, e o linker já assina ad hoc em Apple Silicon. Devem rodar sem notarização [inferência; precisa de teste num Mac real].
- **Código gerado em runtime:** com hardened runtime, exige o entitlement `com.apple.security.cs.allow-jit`, memória `MAP_JIT` e alternância por thread com `pthread_jit_write_protect_np` [não verificado em fonte oficial: as páginas da Apple não puderam ser lidas; a pesquisa anterior do projeto registra o mesmo como hipótese]. O caminho "compilar uma biblioteca e carregar" do engine evita isso.
- **Rust:** `aarch64-apple-darwin` é Tier 1; `x86_64-apple-darwin` caiu para Tier 2.
- **CI:** runners `macos-15` (Apple Silicon) e `macos-15-intel` já estão no workflow.

### 2.4 Android (ARM64)

Três regras da plataforma definem a arquitetura:

1. **O app não pode executar arquivos que ele mesmo gravou.** "Untrusted apps that target Android 10 cannot invoke `execve()` directly on files within the app's home directory" e "Apps should load only the binary code that's embedded within an app's APK file" ([mudanças do Android 10](https://developer.android.com/about/versions/10/behavior-changes-10)). Baixar uma toolchain e compilar no aparelho, como no desktop, não funciona.
2. **A Play proíbe baixar código executável.** "an app may not download executable code (such as dex, JAR, .so files) from a source other than Google Play" ([política da Play](https://support.google.com/googleplay/android-developer/answer/9888379)).
3. **Bibliotecas nativas precisam suportar páginas de 16 KB** para apps com alvo Android 15 ou superior na Play; "NDK version r28 and higher compile 16 KB-aligned by default" ([guia de 16 KB](https://developer.android.com/guide/practices/page-sizes)).

Consequências:

- **O jogo é compilado no desktop e exportado como APK.** O launcher de desktop faz a compilação cruzada com o NDK e empacota. O NDK atual é o r30 ([downloads do NDK](https://developer.android.com/ndk/downloads)), com clang para hosts Windows, Linux e macOS.
- **O código do jogo vai dentro do APK como biblioteca `.so`**; o disco fica fora, no armazenamento do aparelho, porque tem gigabytes.
- **O fallback em runtime tem de ser um interpretador.** Tradução no momento com compilador externo não existe. Um JIT em memória não é proibido pela documentação que encontrei, mas também não achei regra oficial que o garanta; emuladores com JIT existem na plataforma [inferência].
- **Não há processos filhos.** O runtime vira uma biblioteca dentro de uma `NativeActivity`, não um executável iniciado pelo launcher.
- **Assinatura:** todo APK precisa ser assinado. Para uso próprio, uma chave gerada localmente basta. Distribuir APKs de jogos está fora de questão pela regra de legalidade.
- **Ferramentas:** NDK, `cargo-ndk`, Gradle com Android Gradle Plugin 8.5.1 ou superior (exigido para 16 KB), `apksigner`, `adb`. API mínima: 21 se o shell usar SDL3 ([README-android do SDL](https://github.com/libsdl-org/SDL/blob/main/docs/README-android.md)).
- **Rust:** `aarch64-linux-android` é Tier 2 sem ferramentas de host: compila-se para ele, não nele.
- **Gráficos:** Vulkan via wgpu, com GLES como melhor esforço. Drivers de celular variam muito; é o maior risco de desempenho.
- **Teste:** exige aparelhos reais. O emulador do Android não representa GPU nem térmica.

## 3. Matriz console por destino

Legenda de viabilidade: **Viável**, **Com ressalvas**, **Inviável hoje**. "Base" diz de onde partir e se o caminho é **porte** (traduzir código existente, o que herda a licença) ou **reimplementação** (ler a arquitetura e escrever de novo). Fatos de hardware dos consoles são conhecimento público estável e não foram reverificados nesta sessão; fatos sobre projetos vêm de `03-catalogo-de-referencias.md`.

### 3.1 PlayStation 2

CPU principal MIPS R5900 de 64 bits com registradores de 128 bits, FPU não IEEE, duas unidades vetoriais (VU0, VU1) com microcódigo enviado pelo jogo, GPU (GS) de função fixa com 4 MB de memória acessada de formas pouco convencionais, segundo processador (IOP, MIPS R3000) rodando drivers do próprio disco, chip de som (SPU2) e decodificador de vídeo (IPU). Executáveis em claro no disco.

| Destino | Viabilidade | Abordagem | Base e licença | Esforço | Riscos principais |
| --- | --- | --- | --- | --- | --- |
| Windows x64 | **Com ressalvas** | Híbrido: EE traduzido para C++, interpretador e compilação no momento como fallback | Engine atual (MIT). Sem porte de GPL | **M** até o primeiro jogo jogável pelo launcher | Renderer GS mais lento que o PCSX2 nas medições do autor; compilador exigido na máquina do usuário; engine jovem, de um autor |
| Linux x64 | **Com ressalvas** | Igual | Engine atual; fixar toolchain de Linux e portar o `prepare` | **M** | Scripts de preparação só de Windows; variedade de drivers Vulkan |
| macOS ARM64 | **Com ressalvas** | Igual | Engine atual; o upstream tem mantenedor de macOS e build no CI | **M a G** | Caminhos SSE precisam de equivalente ARM conferido; dependência das Command Line Tools; carregar biblioteca recém-compilada durante o jogo precisa ser testado sob as regras de assinatura |
| Android ARM64 | **Inviável no modelo atual; com ressalvas em outro modelo** | Compilação cruzada no desktop, APK exportado, interpretador como único fallback | Engine atual para a CPU. Para o resto, avaliar Play! (BSD, já roda em Android com JIT ARM64 e HLE) como fonte de porte permitido | **GG** | Compute shaders do GS em GPU de celular; sem compilação no momento, tudo o que a análise não achou roda interpretado; térmica; fragmentação de drivers |

Notas:

- O engine tem interpretador do EE e das VUs além da compilação no momento [verificado: `interp.cpp`, `live_build.cpp`, `vu_jit.cpp` no clone fixado; README: "If not, the interpreter runs it"]. Isso torna Android tecnicamente possível, mas o desempenho do caminho interpretado nunca foi medido aqui.
- ARMSX2 mostra que PS2 em celular ARM64 com desempenho existe, com JIT próprio [alegação do README]. É GPL-3.0 e exige BIOS, logo serve de evidência e de leitura restrita, não de base.
- A alavanca de qualidade no desktop é o renderer do GS. Candidatos: evoluir os shaders WGSL atuais, ou avaliar o paraLLEl-GS (LGPL-3.0, Vulkan compute, exige ADR).

### 3.2 PlayStation Portable

CPU MIPS Allegrex de 32 bits, coprocessador vetorial VFPU, GPU (GE) comandada por listas de exibição, um segundo núcleo (Media Engine) que os jogos usam por bibliotecas de áudio e vídeo, 32 ou 64 MB de RAM, mapa de memória fixo sem TLB. O sistema é uma fronteira de biblioteca (`sce*`), identificada por NIDs. **Todo executável de disco de varejo é cifrado (KIRK).**

| Destino | Viabilidade | Abordagem | Base e licença | Esforço | Riscos principais |
| --- | --- | --- | --- | --- | --- |
| Windows x64 | **Com ressalvas** | Estático mais HLE do firmware mais interpretador de reserva | Reimplementação em Rust guiada por `sp00nznet/psprecomp` (MIT), PSPSDK (BSD) e uOFW (MIT); PPSSPP como oráculo. Porte do HLE do PPSSPP (GPL-2.0-or-later) só se o projeto for GPL | **G** (reimplementação) ou **M a G** (com porte GPL) | Nenhum engine de PSP passou de "um jogo"; cobertura de HLE cresce jogo a jogo; codecs ATRAC3+ e vídeo |
| Linux x64 | **Com ressalvas** | Igual | Igual; um runtime novo em Rust com wgpu nasce portátil | **P** depois do Windows | Drivers |
| macOS ARM64 | **Com ressalvas** | Igual | Igual | **P a M** depois do Windows | Ferramentas da Apple; assinatura |
| Android ARM64 | **Com ressalvas** | Compilação cruzada no desktop, APK, interpretador de reserva | Igual. O PPSSPP prova que o hardware de celular sobra para PSP | **G** depois do desktop | Ciclo de vida do app, armazenamento do disco, drivers de GPU, controles por toque |

Notas:

- **Chaves.** O `sp00nznet/psprecomp` implementa a decifragem e declara que o repositório não contém chaves, que o usuário fornece [verificado: README, "no decryption keys"; `docs/DECRYPT.md`]. O Nakagawa embute "the public decryption tables PPSSPP also ships" [verificado: README]. A primeira postura respeita a regra do Reforgeon; a segunda, não. Alternativa sem chave nenhuma: aceitar só executáveis já decifrados pelo usuário com outra ferramenta. É uma decisão do mantenedor.
- **Estado real dos engines:** `sp00nznet/psprecomp` chega ao jogo num título com renderer por software e som não tocado; Nakagawa tem um jogo jogável em Windows; `wizardengineer/psprecomp` renderiza um jogo; `PSPRecomp` tem um perfil [verificado nos READMEs]. Nenhum é "solte qualquer ISO".
- **Por que ainda assim é o melhor segundo console:** uma CPU só, sem TLB, GPU com modelo próximo das APIs modernas, HLE por biblioteca com documentação aberta, executáveis com tabelas de import e relocação (a descoberta de código é mais fácil que no PS2) e família MIPS em comum com o PS2.
- **Codecs.** ATRAC3, ATRAC3+ e vídeo H.264 precisam de decodificador. O caminho pragmático é FFmpeg (LGPL) por FFI, uma exceção a "Rust por padrão" que pede ADR.

### 3.3 Nintendo 64

CPU MIPS VR4300 big-endian, coprocessador RSP programável por microcódigo, rasterizador RDP, sistema na forma da biblioteca libultra ligada ao jogo.

| Destino | Viabilidade | Abordagem | Base e licença | Esforço | Riscos |
| --- | --- | --- | --- | --- | --- |
| Windows, Linux, macOS | **Com ressalvas: só por jogo** | Estático com símbolos vindos de projetos de decompilação | N64Recomp (MIT) como ferramenta; o runtime N64ModernRuntime é GPL-3.0; RT64 (MIT) para vídeo | **G** para integrar como engine externo; depois, trabalho por título | Não existe "solte qualquer ROM": cada jogo precisa de metadados; a política do N64Recomp proíbe contribuições geradas por IA |
| Android | **Com ressalvas** | Igual, com APK | Igual | **G** adicional | RT64 em GPU de celular |

O N64 tem os melhores ports do gênero, mas o modelo é o oposto do Reforgeon: um port artesanal por jogo. Integrar ports prontos seria virar catálogo, não recompilador.

### 3.4 PlayStation 1

CPU MIPS R3000A, coprocessador de geometria (GTE), GPU 2D com truques de 3D, CD.

| Destino | Viabilidade | Abordagem | Base e licença | Esforço | Riscos |
| --- | --- | --- | --- | --- | --- |
| Todos | **Com ressalvas** | Estático mais interpretador; BIOS em HLE | Reimplementação em Rust. `psxrecomp` (PolyForm Noncommercial) e DuckStation (CC BY-NC-ND) não podem ser fonte. `ps1-tests` (MIT) para conformidade | **G** | Sensível a temporização; retorno baixo |

Tecnicamente é o mais simples da família MIPS e reaproveitaria o decodificador. O retorno é que é pequeno: a emulação de PS1 já é perfeita e leve em qualquer aparelho.

### 3.5 GameCube e Wii

CPU PowerPC big-endian (Gekko, Broadway), GPU com combinador de texturas programável (TEV), DSP de áudio. Discos de Wii são cifrados.

| Destino | Viabilidade | Abordagem | Base e licença | Esforço | Riscos |
| --- | --- | --- | --- | --- | --- |
| Windows, Linux, macOS | **Com ressalvas** | Estático PowerPC mais HLE | Reimplementação. `gcrecomp` (MIT) é pequeno e está parado; NWiiRecomp tem licença não livre e está arquivado; Dolphin (GPL-2.0-or-later) é o oráculo | **GG** | Nenhuma infraestrutura de PowerPC é compartilhada com MIPS; chaves de disco no Wii |
| Android | **Com ressalvas** | Igual | Igual | **GG** | Idem |

### 3.6 Xbox 360

CPU PowerPC de três núcleos big-endian, GPU Xenos com shaders, executáveis XEX cifrados.

| Destino | Viabilidade | Abordagem | Base e licença | Esforço | Riscos |
| --- | --- | --- | --- | --- | --- |
| Windows | **Com ressalvas: só por jogo** | Estático PowerPC para C++ mais runtime | XenonRecomp e XenosRecomp (MIT), ReXGlue (BSD com partes do Xenia) | **GG** | Tabelas de salto e limites de função ajustados por jogo; o XenosRecomp avisa "Do not expect it to work out of the box"; chaves |
| Linux, macOS | **Com ressalvas** | Igual | Igual; os runtimes são centrados em Direct3D 12 | **GG** | Portar o renderer |
| Android | **Inviável hoje** | — | — | — | Sem runtime, sem renderer portátil, jogos grandes demais |

É o melhor ecossistema permissivo fora de MIPS. Tem o mesmo defeito do N64 para este produto: é trabalho por jogo.

### 3.7 Xbox original, PS3, PS4

| Console | Viabilidade | Motivo |
| --- | --- | --- |
| Xbox original | **Com ressalvas, esforço GG** | CPU x86 de 32 bits: nem em PC roda direto num processo de 64 bits sem tradução. GPU NV2A complexa. `xboxrecomp` (MIT) existe e é jovem |
| PS3 | **Inviável hoje como recompilador genérico** | Dois conjuntos de instruções (PPU e SPU), sincronização fina entre eles, executáveis cifrados. O RPCS3 já faz o equivalente a recompilar no primeiro boot com LLVM e cache, com anos de trabalho |
| PS4 | **Não recomendado** | CPU x86-64, logo em PC é execução direta com tradução de APIs (o que o shadPS4 faz), e em ARM é tradução completa. Pacotes cifrados e console recente: o risco jurídico cresce e o ganho sobre o emulador é pequeno |

### 3.8 Consoles ainda à venda, Wii U, 3DS, Vita, DS, GBA, Dreamcast

Fora de escopo. Consoles à venda ou recém-descontinuados têm proteção ativa e fabricantes que litigam; ver `02-tradeoffs.md`, seção "Inviável ou não recomendado". Os demais têm emulação madura e nenhum ganho claro com recompilação que justifique uma base nova.

## 4. Leitura da matriz

| Console | Windows | Linux | macOS | Android | Modelo "solte o disco" |
| --- | --- | --- | --- | --- | --- |
| PS2 | Com ressalvas, M | Com ressalvas, M | Com ressalvas, M a G | Outro modelo, GG | Sim |
| PSP | Com ressalvas, G | P depois | P a M depois | Com ressalvas, G depois | Sim |
| N64 | Por jogo, G | Por jogo | Por jogo | Por jogo | Não |
| PS1 | G | G | G | G | Sim, retorno baixo |
| GameCube e Wii | GG | GG | GG | GG | Incerto |
| Xbox 360 | Por jogo, GG | GG | GG | Inviável hoje | Não |
| Xbox, PS3, PS4 | GG ou inviável | — | — | — | Não |

Três conclusões:

1. **A família MIPS com fronteira de sistema conhecida (PS2, PSP, depois PS1) é onde o produto existe.** O decodificador, a descoberta de funções, o emissor de código e o interpretador de reserva podem ser compartilhados; o runtime de cada console, não.
2. **Linux é quase de graça depois do Windows; macOS custa mais por burocracia que por técnica; Android é um segundo produto.** Android pede outro modelo de build, outro empacotamento, outro shell e outra rotina de teste.
3. **PSP deve chegar ao Android antes do PS2.** O hardware de celular sobra para PSP e falta para o GS em compute shaders.

## 5. Não verificado

- Nenhum engine de PSP foi compilado ou executado; o estado de cada um vem do respectivo README.
- Desempenho do interpretador do engine de PS2, em qualquer host.
- Se o wgpu-native publica builds prontos para Android.
- Regras da Apple para JIT e notarização em fonte oficial; comportamento do Gatekeeper com binários compilados localmente.
- Regra oficial do Android sobre JIT em memória para apps comuns.
- Termos de redistribuição do SDK da Apple e do NDK do Android.
- Se as licenças marcadas como "GPL-2.0" pela API (RPCS3, shadPS4, Vita3K) são "only" ou "or later"; isso muda a compatibilidade com GPL-3.0.
