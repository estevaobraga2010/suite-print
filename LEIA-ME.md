# Suite Print 2.1.2

Aplicativo para Windows 10 e 11 de 64 bits. Desenvolvido em Rust com Win32, DXGI, Direct3D 11 e GDI+. O instalador em C# usa o .NET Framework do Windows. Para usar o aplicativo, não é preciso instalar o Rust.

## Começar

Abra `Suite Print.exe` para testar a versão portátil. Se a versão anterior estiver aberta, clique com o botão direito no ícone da bandeja e escolha **Sair**. Fechar a janela de configurações mantém o programa na bandeja.

Para instalar ou atualizar, execute `Instalador\Suite Print Setup.exe`. Se já houver uma instalação registrada para sua conta, o assistente exibe **Atualizar** e mantém a pasta, o atalho e as capturas. Se a versão anterior estiver em execução, saia dela antes de atualizar. A atualização só é aplicada após confirmar no assistente. Não copie o instalador para a pasta da instalação.

A versão portátil usa a subpasta **Capturas** ao lado do executável. A versão instalada usa **Imagens\Suite Print**. O botão **Capturas** abre a pasta padrão. Você também pode escolher outro local ao salvar no editor.

## Vídeo e replay

O Suite Print 2.1.2 usa NVIDIA NVENC para gerar vídeo H.264 com áudio AAC estéreo em MP4. É preciso ter uma GPU NVIDIA com NVENC e driver compatível. Se a inicialização falhar, o programa avisa. Não há troca automática para um codificador de software. Na versão portátil, mantenha a pasta **Media** ao lado de **Suite Print.exe**. O instalador já inclui os arquivos.

Clique no atalho exibido à direita de **Gravar**, **Ativar replay** ou **Salvar clipe**. Pressione a nova combinação ou use os botões e a lista de teclas. Selecione **Salvar atalho** ou pressione **Enter**. Para desfazer a edição, pressione **Esc**. Para voltar ao atalho original daquela função, clique em **Padrão** e salve.

As teclas de função e PrtSc podem ser usadas sozinhas. Combine letras, números ou teclas do teclado numérico com Ctrl, Alt ou Shift. Se a combinação estiver em uso, o aplicativo preserva a anterior. O atalho em amarelo indica que o Windows não liberou o atalho ao abrir o programa.

| Atalho global padrão | Função |
| --- | --- |
| Ctrl + Shift + F8 | Iniciar ou parar uma gravação |
| Ctrl + Shift + F9 | Ligar ou desligar o replay |
| Ctrl + Shift + F10 | Salvar os últimos segundos do replay sem interrompê-lo |

Para gravar uma partida completa, abra o jogo, pressione **Ctrl + Shift + F8** e repita ao terminar. Para salvar só as jogadas, ligue o replay antes de jogar. Ao iniciar, ele está desligado. Ajuste a duração entre 5 e 120 segundos pelo menu e pelos botões **−** e **+**. O replay funciona como o Instant Replay da NVIDIA: guarda sempre os últimos segundos na memória, sem parar e sem gravar no disco. Ao apertar **Ctrl + Shift + F10** a qualquer momento, o app salva esse trecho. Se o replay acabou de ser ligado, o clipe tem o que houver até ali. O MP4 usa uma lista de edição para começar no intervalo escolhido, com precisão de quadro. Salvar um clipe não interrompe nem reinicia o replay. Ao desligar o replay, o trecho em memória que não foi salvo é descartado.

Os modos podem funcionar juntos e compartilham uma sessão de codificação. Parar a gravação não desliga o replay. O painel e o menu da bandeja exibem os controles. Fechar o painel deixa o programa na bandeja. Para encerrar, escolha **Sair** e aguarde a finalização do MP4. Se o Windows for interrompido antes da finalização de uma gravação, um arquivo de recuperação .ts poderá permanecer na pasta de vídeos.

### Tela e som

- O vídeo inclui a **tela 1 inteira**, inclusive notificações e outras janelas que ficarem visíveis. A saída é 16:9, esticando quadros 4:3 sem adicionar barras. Se o próprio jogo já desenhar barras dentro da imagem, elas estarão no vídeo. Para evitar mudanças de modo no início, comece com o jogo já em tela cheia. O aplicativo usa duplicação da tela do Windows. Conteúdo protegido ou drivers incompatíveis podem impedir a captura.
- **Desktop inteiro** usa a saída de áudio padrão do Windows.
- **Microfone** soma a sua voz ao som do vídeo e vem desligado. Clique no ícone para ligar (verde) ou mutar (risco vermelho), na janela ou no menu da bandeja, inclusive durante a gravação e o replay. Escolha o dispositivo na lista ao lado; a barra sobe quando a sua voz chega. O Suite Print só abre o microfone quando ele está ligado e a janela está visível ou há gravação ou replay.
- Em **Selecionar jogo**, escolha o executável em execução, por exemplo **cs2.exe**. Outra opção é escolher **Só o jogo** com **Jogo em foco** e ligar a gravação ou o replay pelo atalho enquanto o jogo estiver em primeiro plano. O som fica vinculado àquele processo e seus filhos. Isso não limita a imagem à janela do jogo. Ao encerrar o processo, a gravação e o replay param. Se reiniciar o jogo, selecione o processo novamente.
- Para mudar as opções, primeiro desligue a gravação e o replay. Escolha resolução, quadros por segundo, bitrate, formato e modo de taxa na seção **Vídeo**. Clique no nome de um ajuste para ver a explicação. O padrão inicial é 1080p60 a 12 Mb/s, com 30 segundos de replay. A taxa e a duração determinam o consumo de memória. Em resolução nativa, a imagem segue diretamente do DirectX para o NVENC. Quando o tamanho muda, o redimensionamento usa CPU e a codificação continua na GPU.
- **Vídeos** abre a pasta de saída, localizada em **Videos** ao lado do executável portátil ou em **Vídeos\Suite Print** na edição instalada. Os arquivos ficam locais, sujeitos à sincronização que você configurar no Windows.
- O aplicativo não usa as notificações do Windows. Início e fim da gravação, replay, arquivos salvos e falhas aparecem por instantes no canto inferior direito da janela, no máximo dois por vez. Com a janela fechada, o ícone da bandeja mostra um ponto vermelho (gravação) ou verde (replay).
- Se um atalho estiver ocupado, use os botões ou o menu da bandeja. O Suite Print não altera as teclas de outros aplicativos.

## Capturar e editar

- O atalho inicial é **Ctrl + Shift + S**. Se o atalho estiver ocupado, selecione outra combinação e clique em **Salvar atalho**. As duas versões compartilham o atalho e a preferência de salvar diretamente.
- Para recortar no CS2, deixe **Em tela cheia, salvar direto sem recortar** desligado. Use o atalho com o jogo em foco. O app congela a imagem primeiro. Arraste na imagem para abrir o editor. O jogo pode minimizar quando a seleção recebe o foco em tela cheia exclusiva.
- **Espaço** seleciona a imagem inteira. **Esc** ou o botão direito cancela o recorte. O tamanho exibido durante a seleção corresponde aos pixels de origem, inclusive quando o monitor está esticando a imagem.
- O **temporizador** permite abrir menus antes da captura. Para capturar imediatamente, escolha **Sem atraso**.
- Em **Desenhar**, escolha ponta redonda, quadrada, marca-texto ou tracejado e a espessura, de 1 a 100 pixels: arraste a bolinha da barra, e um círculo acima dela mostra o tamanho real do pincel na tela. A roda do mouse sobre a barra ajusta de 1 em 1. Com um desenho selecionado, a barra muda a espessura dele. O botão com a onda define a **suavização**: nenhuma, leve, média ou forte. Traços próximos formam um desenho só: um clique seleciona o desenho inteiro, e dois cliques selecionam só o traço sob o mouse, para mover, mudar a cor ou excluir sem mexer no resto. **Separar traços** desfaz a união de vez.
- **Seta** pode ter uma ponta, duas ou nenhuma. **Retângulo** pode ser contorno, preenchido ou destaque transparente. O preenchido cobre informações: confira o resultado antes de compartilhar. O arquivo original continua intacto se você salvar com outro nome. Segure **Shift** para linhas retas, ângulos de 45° e quadrados.
- Clique em um desenho, seta, retângulo, texto ou imagem, com qualquer ferramenta menos a borracha, para mover, ajustar pelas alças, mudar a cor ou excluir com **Delete**.
- **Borracha** apaga só onde passar ou o traço inteiro. Ela não apaga imagens inseridas nem a captura; textos saem no modo **Traço inteiro**, e retângulos preenchidos sempre saem inteiros.
- Teclas: **P** pincel, **A** seta, **R** retângulo, **E** borracha, **T** texto.
- Em **Texto**, clique para inserir, arraste para mover e use a alça para redimensionar. Dois cliques editam o texto e **Delete** o remove. **Ctrl + Enter** aplica. Em **Inserir imagem**, escolha o arquivo: ela aparece no centro da captura, pronta para arrastar, redimensionar pelos cantos ou girar pela alça. Perto do meio da captura aparecem linhas de guia: a imagem é puxada aos poucos e a linha fica azul quando está centralizada. Ao girar, o ângulo aparece no alto e a imagem para em 0°. Segure **Shift** para mover ou girar sem o ímã. **Excluir imagem**, embaixo, ou **Delete** remove a imagem selecionada.
- Para mexer em um texto ou imagem, clique nele com qualquer ferramenta: o editor troca de ferramenta sozinho. Com uma ferramenta de desenho, clicar seleciona e arrastar desenha por cima. Entre **Texto** e **Inserir imagem**, basta clicar no que você quer mexer. Para escrever sobre uma imagem, crie o texto fora dela e arraste. O texto usa as mesmas guias de centro da imagem.
- O botão com o nome da fonte abre a lista de fontes instaladas. Digite para buscar, use a roda ou as setas para percorrer e clique para aplicar. Negrito, itálico, sublinhado, tachado e tamanho ficam na parte de baixo. **Esc** ou **Enter** fecha.
- **Ctrl + Z** desfaz, **Ctrl + Y** refaz, **Ctrl + C** copia a imagem final e **Ctrl + S** salva em PNG. A roda do mouse amplia ou reduz a partir do ponteiro, o botão direito arrasta a visualização e **Ctrl + 0** ajusta a imagem. O zoom não altera a resolução salva.

## Desenvolvimento

- `src` contém o aplicativo, o empacotador de ícones e os testes de captura. `assets` contém o ícone, gerado por `node tools/icon.mjs`, e a fonte Inter (licença SIL OFL 1.1, em `assets\fonts\LICENSE.txt`), embutida no executável. `CLAUDE.md` traz as orientações de desenvolvimento e design. `setup` contém o assistente de instalação. `target` contém as saídas geradas pelo Cargo.
- Rode `Build.ps1` no PowerShell com Rust estável x86_64 para Windows e .NET Framework 4.x. Use `-Offline` se as dependências do Cargo já estiverem em cache. O script executa os testes locais, gera o executável e o instalador e compara o SHA-256 do aplicativo com o conteúdo do instalador.
- O teste interativo `cargo test --bin suiteprint live_game_window -- --ignored --nocapture` exibe uma janela sintética em tela cheia. Ele deve ser executado em um desktop desbloqueado. Um jogo em tela cheia exclusiva requer validação adicional no jogo.
- `tests\Installer.ps1` simula instalação e atualização a partir da versão anterior, com uma chave temporária de teste no Registro. Ele espera encontrar o executável antigo na pasta pai.
- O projeto original em C# e seu instalador continuam na pasta pai. O script de compilação da versão Rust só atualiza os arquivos desta pasta.

