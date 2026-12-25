<p align="center"><img src="logo/logo_128.png" alt="Logo do Midway of Madness Plus" width="96"></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.es.md">Español</a> · <b>Português (Brasil)</b> · <a href="README.zh-CN.md">简体中文</a></p>

# Midway of Madness Plus

Um assistente em tempo real para o evento **Circo da Loucura** (Midway of Madness) do Dota 2. Ele acompanha a sua partida e indica qual herói escolher, o que comprar em cada loja e em qual ordem, qual recompensa pegar e qual habilidade aprender. O aplicativo desenha tudo diretamente sobre o jogo.

**[Baixe a versão mais recente](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest)**, extraia o arquivo e abra `Midway of Madness Plus v2.exe`. Windows 10/11, sem precisar instalar nada.

![Compras marcadas em ordem na própria loja do Dota](docs/screenshots/shop-marks.png)

## Recursos

### Na loja
As compras são numeradas diretamente na loja do Dota: **COMPRAR 1, 2, 3**, na ordem que cabe no seu ouro. As marcações são apenas visuais: os cliques passam direto para o jogo e desaparecem assim que a loja fecha.

- **Itens completos**: quando o ícone grande no topo é o que você deve clicar, a marcação aparece nele. **CONCLUIR** significa que você já tem os componentes.
- **FIXAR** marca uma coluna que você vai querer depois, e **RENOVAR** aparece quando nada na loja ajuda a sua build.
- **Aprimoramentos** só são sugeridos quando valem o ouro, indicando em qual item colocá-los quando isso faz diferença.
- **Sem chutes**: se um preço não puder ser lido com certeza, aparece **?** em vez de uma dica errada.

<img src="docs/screenshots/buy-next.png" alt="O mesmo plano na janela, mostrando o que ainda falta" width="560">

### Uma build que dá para completar
Uma build alvo para o seu herói que cabe no ouro da partida, mostrando o progresso de cada item e qual componente comprar em seguida. Itens para ouro sobrando ficam listados à parte.

**Mais opções** abre outros itens que você pode montar, cada um com seus componentes. **Itens de fim de jogo que vencem** mostra com que frequência partidas públicas com um item completo foram vencidas com o seu herói. Itens caros parecem melhores ali porque partidas vencidas duram mais.

Clique em um item de fim de jogo para ver como ele é montado. Passe o mouse sobre qualquer item, aprimoramento ou lembrança para ver o que ele faz.

<img src="docs/screenshots/target-build.png" alt="Build alvo, item em montagem, extras e itens de fim de jogo" width="480">
<img src="docs/screenshots/more-options.png" alt="Mais opções, cada item com seus componentes" width="480">
<img src="docs/screenshots/late-game-items.png" alt="Um item de fim de jogo com seus efeitos e receita" width="600">

### Escolha de herói
Os melhores heróis para a equipe que você tem, com o motivo, na tela de escolha e na janela. O aplicativo sabe quais heróis vencem e perdem juntos. Heróis que ainda faltam para a conquista sobem na lista.

<img src="docs/screenshots/hero-popup.png" alt="Três melhores heróis na tela de escolha" width="700">
<img src="docs/screenshots/pick-a-hero.png" alt="A lista mais completa de heróis na janela" width="700">

### Recompensas
O que escolher do Ranzinza, dos palhaços e de outros visitantes como Ferris, Ditto ou Ovaldo.

<img src="docs/screenshots/reward-popup.png" alt="A melhor recompensa marcada" width="700">

### Habilidades, dicas do herói e próximo chefe
Um pequeno aviso quando há um ponto de habilidade livre, a ordem para os próximos níveis e o que ajuda na próxima rodada de chefe.

<img src="docs/screenshots/skill-popup.png" alt="Aviso de habilidade ao lado do herói" width="700">
<img src="docs/screenshots/skills-and-boss.png" alt="Dicas do herói, ordem de habilidades e próximo chefe" width="460">

### Sua equipe
O que a equipe faz bem e o que falta. Clique em um aliado no jogo para ver os itens dele aqui. **A equipe já tem** marca auras e itens de equipe automaticamente, e você também pode marcar manualmente. O que estiver marcado não é sugerido para você.

<img src="docs/screenshots/team.png" alt="Itens dos aliados, o que a equipe já tem e pontos fortes da equipe" width="560">

### Tudo em uma janela
Ideal para um segundo monitor. Há também uma janela compacta com apenas a próxima compra, habilidade e recompensa, e uma sobreposição grande para jogar em uma única tela.

<img src="docs/screenshots/main-window.png" alt="A janela durante uma partida" width="800">
<img src="docs/screenshots/compact-window.png" alt="A janela compacta" width="320">

### Coleção e conquistas
Antiguidades e lembranças são marcadas automaticamente quando você as obtém. Clique em uma antiguidade para ver seus bônus, receita e heróis com quem combina. Aponte para uma conquista no Dota para copiar o progresso, ou adicione uma captura de tela dela em **Adicionar captura de tela**. O aplicativo sempre busca a vitória: algo que falta na coleção só vem primeiro quando é quase tão bom quanto a melhor opção. **Minhas estatísticas** mostra o seu histórico de partidas, apenas para você.

<img src="docs/screenshots/collection.png" alt="Antiguidades e lembranças" width="700">
<img src="docs/screenshots/achievements.png" alt="Progresso de conquistas" width="700">

### Última partida
Enquanto não há partida em andamento, a janela mostra como foi a última: duração, mortes, ouro, o que deu certo, o que deu errado e cada loja. O valor dos seus itens é comparado com partidas públicas da mesma dificuldade.

<img src="docs/screenshots/last-run.png" alt="A última partida" width="800">

### Idiomas
O aplicativo está disponível em inglês, russo, espanhol, português (Brasil) e chinês simplificado, usando os nomes oficiais do Dota. O idioma é detectado a partir do Dota e pode ser alterado em **Configurações > Idioma**.

O aplicativo lê os textos do Dota na tela, então o idioma do próprio Dota também importa:

| Idioma do Dota | Leitura da tela |
|---|---|
| Inglês | testado em capturas de tela de partidas reais |
| Russo, espanhol, português (Brasil) | novo: testado com os textos oficiais do Dota, ainda não validado em partidas reais |
| Chinês simplificado | novo: testado da mesma forma, ainda não validado em partidas reais. Um **?** no lugar do preço aparece um pouco mais vezes |

**Jogando Dota em russo ou chinês?** O aplicativo precisa do reconhecimento de texto do Windows para esse idioma. Um Windows no mesmo idioma geralmente já tem. Caso contrário, abra as configurações do Windows em **Hora e idioma > Idioma e região** (**Idioma** no Windows 10), escolha **Adicionar um idioma** e adicione **Russo** ou **Chinês (Simplificado, China)**. Você não precisa mudar o idioma do Windows. O aplicativo avisa quando estiver faltando e traz um botão para abrir essas configurações.

Se algo for lido errado, por favor [reporte o problema](https://github.com/umidsodikov/midway-of-madness-plus/issues) com uma captura de tela. Enquanto isso, você pode jogar Dota em inglês e manter o aplicativo em português.

### Configurações
Cada recurso tem o seu próprio botão de ativação.

<img src="docs/screenshots/settings.png" alt="Configurações" width="800">

### Aprende com partidas reais
Itens, lembranças, aprimoramentos, heróis e equipes inteiras são avaliados com mais de 100 mil partidas públicas do evento, vencidas e perdidas, dando mais peso às dificuldades maiores. A maior parte desses dados vem do [DC Build Brain](https://github.com/madonchik123/dc-build-brain), que analisa replays públicos e compartilha os resultados. O aplicativo baixa resultados atualizados automaticamente.

**Nenhum guia vence todas as partidas.** O Midway of Madness Plus segue o que venceu com mais frequência em partidas públicas. Veja a taxa de vitória dos jogadores nessas partidas. Eles não estavam usando este aplicativo, e bons jogadores também fazem melhores escolhas, então isso mostra o que esperar e não é uma garantia.

| Dificuldade | Todas as partidas vencidas | Vitórias entre quem chegou ao chefe final | Mesmo grupo, com escolhas mais bem avaliadas |
|---|---|---|---|
| Coringa | 69% | 82% | 91% |
| Bobo da Corte | 43% | 62% | 77% |
| Arlequim | 21% | 43% | 58% |
| Rei Boneco | 35% | 57% | 74% |
| Insanidade (6) | 21% | 40% | 58% |
| Nível 7 | 20% | 37% | 52% |
| Nível 8 ou superior | 28% | 46% | 65% |

"Escolhas mais bem avaliadas" são os 20% de jogadores cujos itens, lembranças e aprimoramentos recebem a maior nota do modelo, comparados a jogadores do mesmo herói, dificuldade e ouro semelhante. Medido em partidas que o modelo não usou no treinamento.
O modelo aprende só com Rei Boneco e dificuldades maiores. Os níveis mais fáceis da tabela mostram como as notas dele funcionam ali. Palhaço fica de fora: muitos jogadores só juntam lembranças nela.

## O que ele não faz

O Dota não informa aos aplicativos o seu progresso no evento, então o aplicativo não consegue carregar tudo sozinho:

- **Conquistas não sincronizam sozinhas.** Abra a tela de Conquistas do evento no Dota e aponte para uma conquista: o aplicativo copia o progresso da dica flutuante. Uma captura de tela tirada com a lista aberta também funciona. Faça isso de novo para atualizar.
- **Sua coleção não é carregada na primeira vez.** Aponte para as conquistas de antiguidades e lembranças para copiar o que você já tem, ou clique nos itens da coleção no aplicativo para marcá-los.
- **Partidas anteriores ao uso do aplicativo não aparecem.** **Minhas estatísticas** mostra apenas partidas em que o aplicativo estava aberto.
- **Novas antiguidades e lembranças só são registradas enquanto o aplicativo está aberto.** Uma lembrança conta após derrotar o primeiro chefe.
- **Pode perder algum registro**, porque conquistas e lembranças são lidas da tela. Dois pares de lembranças também têm ícones idênticos, então de vez em quando pode ser preciso marcar uma manualmente.

## Configuração

1. Baixe o arquivo zip em [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest) e extraia.
2. Abra **`Midway of Madness Plus v2.exe`**. A janela de Configuração mostra o que falta, com um botão ao lado de cada item.
3. O Dota precisa de uma opção de inicialização para enviar os dados da partida. No Steam: **Biblioteca** > clique com o botão direito em **Dota 2** > **Propriedades** > **Opções de inicialização**, e adicione `-gamestateintegration`. Depois reinicie o Dota.
4. Nas configurações de vídeo do Dota, escolha **Janela sem bordas** para que as marcações possam aparecer por cima.

Depois é só jogar. Seu herói e sua partida são detectados automaticamente.

**Vindo de uma versão anterior?** Coloque a pasta `v2` extraída dentro da pasta do programa antigo antes de abrir pela primeira vez. Sua coleção, conquistas e partidas anteriores são copiadas, e os arquivos antigos continuam intactos. Feche o programa antigo antes: com os dois abertos, as marcações aparecem duplicadas.

| Tecla | Efeito |
|---|---|
| Ctrl+Alt+M | ativar/desativar marcações |
| Ctrl+Alt+K | ativar/desativar sobreposição grande |
| Ctrl+Alt+J | ler a loja novamente |

Você pode alterar os atalhos em Configurações. Se outro programa já usar uma tecla, a janela avisa.

## Linux

Novo e ainda não testado em uma partida real: foi testado no X11, GNOME, KDE Plasma e sway com capturas de tela de lojas reais. Por favor, [reporte](https://github.com/umidsodikov/midway-of-madness-plus/issues) o que funciona e o que não funciona.

1. Baixe o arquivo `linux` em [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest), extraia e execute `./midway-of-madness-plus` em um terminal. `./add-to-menu.sh` adiciona o aplicativo ao menu de programas.
2. No Steam, defina as opções de inicialização do Dota como `SDL_VIDEO_DRIVER=x11 %command% -gamestateintegration`. Em desktops Wayland, as marcações não podem ser desenhadas sobre o Dota sem a primeira parte.
3. Clique em **Configurar** ao lado do arquivo do Dota na janela de Configuração, reinicie o Dota e escolha **Janela sem bordas** nas configurações de vídeo.

A janela abre no Chrome, Chromium, Brave, Vivaldi ou Edge sem abas, ou no seu navegador padrão. No Steam Deck, funciona apenas no Modo Desktop. A leitura do Dota em russo ou chinês não exige download adicional no Linux.

## Perguntas frequentes

**É seguro usar?** Ele usa apenas o que o Dota envia pela integração oficial de estado de jogo (Game State Integration) da Valve e o que está visível na sua tela. Ele não lê a memória do jogo, não injeta nada e não clica nem digita por você.

**Não mostra dados da partida.** Verifique a opção de inicialização do passo 3 e reinicie o Dota. **Configurações > Verificar configuração** mostra qual passo está faltando. O aplicativo escuta apenas no seu próprio PC (`localhost:3040`).

**As marcações não aparecem.** Coloque o Dota em modo Janela sem bordas e verifique se **Marcações na loja do Dota** está ativado em Configurações.

**Não abre.** Ele precisa do Microsoft Edge WebView2, que já vem instalado na maioria dos PCs com Windows 10/11.

**O Windows avisa sobre editor desconhecido.** O programa não possui assinatura digital. Todo o código-fonte está disponível aqui se você preferir compilá-lo por conta própria.

**Onde ficam meus dados?** Na pasta `data` ao lado do programa. Para atualizar, clique em **Atualizar agora** quando a janela avisar que há uma nova versão ou ative **Configurações > Instalar atualizações automaticamente**. Também é possível substituir o executável manualmente e manter essa pasta.

## Para desenvolvedores

```
src/core/    as decisões: leitura da loja, build, plano (Rust, sem código Windows) e testes
src/app/     o programa: tela, marcações, janela, configuração (partes Linux em src/app/src/linux)
src/ui/      a página exibida na janela
src/tests/   o programa inteiro testado com capturas de tela
cloud/       o leitor de replays executado no GitHub Actions
data/        dados do evento, atualizados diariamente
dev/         como o aplicativo é construído, treinamento do modelo, verificações
docs/        guia do jogador (README.txt no zip) e capturas de tela
tools/       atualização diária dos dados
logo/        arquivos de logo
```

[Como o aplicativo é construído](dev/DESIGN.md) explica cada parte.

Para compilar, você precisa do **Rust GNU toolchain** ([rustup.rs](https://rustup.rs)) e do **WinLibs GCC** ([winlibs.com](https://winlibs.com), x86_64, POSIX threads), extraído em `%USERPROFILE%\winlibs`.

```powershell
rustup default stable-x86_64-pc-windows-gnu
$env:PATH = "$env:USERPROFILE\winlibs\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "x86_64-w64-mingw32-gcc"
cd src\core; cargo test --release
cd ..\app; cargo build --release
```

O executável é `target\release\mom_plus.exe`. É um único arquivo e funciona de forma independente.

No Linux: `cd src/app && cargo build --release`, apenas com Rust e um compilador C instalados.

## Créditos

- **[DC Build Brain](https://github.com/madonchik123/dc-build-brain)** por madonchik123: principal fonte de dados de partidas usadas para treinar o aplicativo. Obrigado por compartilhar.
- [OpenDota](https://www.opendota.com): dados públicos de partidas.
- [Midway of Madness wiki](https://midway-of-madness-wiki.pages.dev/): itens, lembranças, aprimoramentos e imagens.

Sem afiliação ou endosso da Valve. Dota 2 é uma marca registrada da Valve Corporation.

## Licença

[MIT](LICENSE). Os arquivos do carregador WebView2 em `src/vendor-wv` pertencem à Microsoft e mantêm sua própria licença.
