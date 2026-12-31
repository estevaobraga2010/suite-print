<p align="center">
  <img src="docs/images/banner.png" alt="Suite Print: captura, edição, gravação e replay em um só aplicativo">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/vers%C3%A3o-3.0.1-FF7A1A" alt="Versão 3.0.1">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-FF7A1A" alt="Windows 10 e 11">
  <img src="https://img.shields.io/badge/feito%20em-Rust-FF4438" alt="Feito em Rust">
  <img src="https://img.shields.io/badge/idiomas-5-F5C261" alt="5 idiomas">
</p>

<p align="center">
  <a href="../../releases/latest"><b>Baixar</b></a> ·
  <a href="docs/MANUAL.md"><b>Manual</b></a> ·
  <a href="#atalhos"><b>Atalhos</b></a> ·
  <a href="#desenvolvimento"><b>Desenvolvimento</b></a>
</p>

O Suite Print captura a tela, edita a imagem, grava vídeo e salva os últimos segundos do jogo. Os arquivos ficam no seu computador.

## Recursos

| | |
| --- | --- |
| **Captura** | Recorte uma área ou pegue a tela inteira por atalho, com temporizador. Funciona com jogos em tela cheia. |
| **Editor** | Pincel com suavização, setas, retângulos, texto, imagens e borracha. Cada item continua editável até salvar. As últimas capturas ficam na tela inicial. |
| **Gravação** | Vídeo MP4 de 720p a 4K, a 30 ou 60 quadros por segundo, em H.264, codificado pela placa de vídeo: NVIDIA, AMD ou Intel. Dá para pausar e continuar no mesmo vídeo. |
| **Replay** | Guarda sempre os últimos 5 a 120 segundos na memória. Um atalho salva o trecho sem interromper nada. |
| **Som** | Som do computador ou só do jogo, com microfone opcional. |
| **Ajuda** | Tutorial rápido na primeira abertura e um **?** ao lado de cada ajuste, com a explicação. |
| **Idiomas** | Português, inglês, russo, chinês e japonês. |

## Imagens

### Tela inicial

<img src="docs/images/inicio.png" alt="Tela inicial com as placas laranja, os botões de capturar, gravar e replay e os ajustes à direita">

### Editor

<img src="docs/images/editor.png" alt="Editor com uma paisagem marcada por texto, seta e retângulo">

### Gravação e replay

<img src="docs/images/gravando.png" alt="Tela com gravação e replay ligados, o botão de pausar e a aba de vídeo aberta">

## Instalar

<img src="docs/images/instalador.png" alt="Instalador do Suite Print durante a cópia dos arquivos">

### Pelo navegador

1. Baixe o instalador na [versão mais recente](../../releases/latest).
2. Execute e siga o assistente. O instalador não tem assinatura digital: se aparecer **O Windows protegeu o computador**, clique em **Mais informações** e em **Executar assim mesmo**.

Se já houver uma instalação, ele mostra **Atualizar** e mantém suas capturas, o atalho e as preferências.

### Pelo PowerShell

Cole no PowerShell para baixar a versão mais recente e abrir o instalador. O mesmo comando serve para atualizar:

```powershell
$ProgressPreference = 'SilentlyContinue'
$setup = "$env:TEMP\SuitePrintSetup.exe"
Invoke-WebRequest 'https://github.com/estevaobraga2010/suite-print/releases/latest/download/SuitePrintSetup.exe' -OutFile $setup -UseBasicParsing
& $setup
```

### Antes de atualizar

Feche o aplicativo pelo ícone da bandeja, em **Sair**. Fechar a janela só o minimiza para a bandeja.

**Requisitos:** Windows 10 (versão 2004 ou mais recente) ou Windows 11, de 64 bits. Gravação e replay usam o codificador da sua placa de vídeo, reconhecido sozinho: NVENC (NVIDIA), AMF (AMD) ou Quick Sync (Intel). Mantenha o driver atualizado. Sem nenhum deles, o vídeo é gerado pelo processador, o que pesa mais no jogo.

As capturas ficam em `Imagens\Suite Print` e os vídeos em `Vídeos\Suite Print`.

<details>
<summary>Usar sem instalar</summary>

Depois de [compilar](#desenvolvimento), mantenha `Suite Print.exe` e a pasta `Media` juntos e abra o executável. As capturas ficam em `Capturas` e os vídeos em `Videos`, ao lado dele.

</details>

## Atalhos

| Atalho padrão | Função |
| --- | --- |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> | Capturar a tela |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F8</kbd> | Iniciar ou parar a gravação |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F7</kbd> | Pausar ou continuar a gravação |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F9</kbd> | Ligar ou desligar o replay |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F10</kbd> | Salvar os últimos segundos |

Todos podem ser trocados no aplicativo: clique no atalho e pressione o comando que quiser. As teclas do editor estão no [manual](docs/MANUAL.md#capturar-e-editar).

## Desenvolvimento

O aplicativo é escrito em Rust, com Win32, DXGI, Direct3D 11 e GDI+. O instalador é C# com WPF e usa o .NET Framework do Windows.

> [!NOTE]
> Esta parte é só para quem vai mexer no código. Para usar o aplicativo, veja [Instalar](#instalar).

É preciso ter o [Git](https://git-scm.com) com [Git LFS](https://git-lfs.com), o [Rust](https://rustup.rs) e o .NET Framework 4.x, que já vem no Windows. O projeto usa a versão GNU do Rust:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
```

Baixe o código e gere o aplicativo e o instalador:

```powershell
git lfs install
git clone https://github.com/estevaobraga2010/suite-print.git
cd suite-print
rustup override set stable-x86_64-pc-windows-gnu
powershell -ExecutionPolicy Bypass -File .\Build.ps1
```

O script roda os testes, gera `Suite Print.exe` e `Instalador\Suite Print Setup.exe` e confere se o instalador contém o mesmo executável. Use `-Offline` se as dependências do Cargo já estiverem em cache.

| Pasta | Conteúdo |
| --- | --- |
| `src` | Aplicativo, testes e o programa que grava ícone e versão no executável |
| `setup` | Instalador e desinstalador |
| `assets` | Ícone, gerado por `node tools/icon.mjs`, paisagem de exemplo e fonte Wix Madefor Display |
| `Media` | FFmpeg e suas licenças |
| `docs` | Manual e imagens do README |
| `tools` | Geradores do ícone, do banner e da cena de exemplo |
| `tests` | Teste do instalador. `fixtures` guarda a versão 1.0.0, usada para testar a atualização |

Depois do build, `tests\Installer.ps1` testa instalação, atualização, remoção e as telas do instalador com uma chave temporária no Registro, sem tocar na instalação real.

O teste `cargo test --bin suiteprint live_game_window -- --ignored --nocapture` abre uma janela em tela cheia e precisa de um desktop desbloqueado. Um jogo em tela cheia exclusiva requer validação no próprio jogo.

## Créditos

- **Estevão Braga:** ideia, direção do projeto, decisões de design e testes no uso real.
- **Claude**, IA da [Anthropic](https://www.anthropic.com): programação, design e testes automatizados, em parceria com Estevão pelo Claude Code.

## Licenças de terceiros

- FFmpeg, usado como executável separado: LGPL 3. Veja `Media\FFmpeg.txt` e `Media\LICENSE.txt`.
- Fonte Wix Madefor Display: SIL OFL 1.1. Veja `assets\fonts\LICENSE.txt`.
