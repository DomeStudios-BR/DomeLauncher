# Guia para agentes e contribuidores

## Escopo e início de trabalho

Estas instruções valem para todo o DomeLauncher, por referência no `AGENTS.md` da raiz.
Instruções explícitas da tarefa têm prioridade sobre este guia.

1. Confirme raiz, branch e alterações existentes com `git status --short` e `git branch --show-current`.
   Não confunda este checkout com cópias em outras pastas; preserve alterações de terceiros.
2. Leia este guia e, para integrações, [API.md](API.md).
3. Use `rg` e `rg --files` para localizar o fluxo real. Evite varrer dependências e builds.
4. Siga a chamada da interface até o comando Rust, persistência ou serviço externo antes de editar.
5. Faça a menor mudança coesa que resolve a tarefa. Evite refatorações e atualizações sem relação com o pedido.

## Desenvolvimento da Dev-GPUI

Execute `cargo run --locked` na raiz. Use `cargo build --release --locked` para gerar o
executável em `target/release`. O código nativo fica em `src` e os recursos em `assets`.
O aplicativo usa GPUI 0.2.2 e Tokio. A UI chama os serviços Rust diretamente, liga operações longas ao
runtime Tokio e atualiza o estado na thread da janela. A pasta de dados, o formato dos arquivos de
instância e a proteção DPAPI no Windows vêm da implementação anterior. Use uma pasta de dados isolada
via `XDG_DATA_HOME` no Linux ao testar alterações que gravam dados.

No Linux, tenha Vulkan e um driver com suporte a Vulkan, Fontconfig, OpenSSL, Wayland, XCB, X11 e
xkbcommon. A janela de autenticação usa GTK 3 e WebKitGTK 4.1 no Linux e WebView2 no Windows.
A compilação do reprodutor de vídeo requer NASM. No Linux, instale também os arquivos de
desenvolvimento do ALSA e o FFmpeg para a decodificação alternativa. As dependências usadas pela
CI estão no workflow de validação.
O lockfile fixa o conjunto de dependências compatível com GPUI 0.2.2, inclusive a versão de libc que
compila com o xattr 0.2.3, dependência transitiva do cliente HTTP do GPUI. Use `--locked` nas builds.

| Caminho | Responsabilidade |
| --- | --- |
| `src/interface.rs`, `src/interface/` | Janela, estado de navegação, componentes e telas nativas |
| `src/aplicacao/`, `src/comandos/` | Serviços Rust de instâncias, conteúdo, Java e rede |
| `src/servicos.rs` | Eventos de operações e estado do diagnóstico de crash |
| `src/launcher.rs` | Modelos, dados locais e persistência protegida |
| `src/`, `index.html`, `scripts/verificar-*` | Interface e verificações de referência visual e funcional |

A referência é o commit `0f3acda` da Dev-Tauri. Confira o tamanho padrão de 1280 × 800, o mínimo de
960 × 640, a barra lateral de 81 px, a barra superior de 68 px, o raio de 41 px, as fontes Minecraft
e Sora e os ícones pixelados, além dos estados de carregamento, erro, vazio e seleção. Compare as duas
janelas com os mesmos dados, escala e resolução. Capture também a abertura de modais, foco por teclado
e os estados do painel social.

O Início, a Biblioteca, a criação de instâncias, a barra de jogo, a busca no Modrinth e no CurseForge,
as consultas de conteúdo, mundos, servidores e logs da instância e as seis abas de Configurações já têm
interface nativa. A criação de instâncias mostra um ícone aleatório do catálogo original. O mesmo
editor disponível em Projetos abre na criação e na aba Configuração de uma instância. O ícone
gerado guarda o fundo e o símbolo no PNG para restaurar a edição em outra sessão do GPUI.
O formulário de criação começa com Forge e a primeira versão permitida pela configuração de
snapshots. A pesquisa filtra as versões na ordem do manifesto. Enter escolhe a primeira opção
e Escape fecha a lista. As consultas de loader descartam respostas de uma seleção anterior.
A criação segue em segundo plano com um cartão por tarefa. Ao concluir, o cartão desaparece
após três segundos. Em caso de falha, a mensagem fica visível até o usuário dispensá-la.
A área de conteúdo recebe arquivos pela seleção nativa ou por arrasto e permite
ativar, desativar e excluir conteúdo instalado. O onboarding e o modal Microsoft usam GPUI. A janela com a página oficial do
provedor roda em um processo auxiliar e devolve o endereço do callback por um pipe. Preserve a validação
da origem, do caminho, do estado da tentativa e do PKCE, além do encerramento do filho quando o launcher
fechar. As credenciais usam os arquivos protegidos do núcleo. O onboarding armazena sua conclusão
na pasta de dados do launcher e reconhece instalações com contas ou instâncias existentes.

As Configurações GPUI usam o `settings.json` existente. As abas cobrem pasta de instâncias,
snapshots, cor de destaque, Discord Rich Presence, minimização ao iniciar o jogo, RAM, argumentos
JVM, Java, tamanho da janela do Minecraft, sincronização entre instâncias e contas. A gravação é
assíncrona e o fechamento da janela aguarda preferências alteradas. A sincronização usa o mesmo
serviço de criação e lançamento de instâncias. Valide comunicação com o Discord e instalação de
Java nas plataformas de distribuição.

Na aba Configuração de uma instância, Versão e Loader consulta o manifesto do Minecraft e carrega
as versões do loader sob demanda. Alterar usa a migração do núcleo, com backup e tratamento dos
mods incompatíveis. Desempenho grava RAM própria, resolução e argumentos JVM em `instance.json`.
As gravações de desempenho são agrupadas durante a edição. Opções do Minecraft mostra valores de
`options.txt`, oferece o padrão do jogo e salva somente os campos alterados. A gravação mantém
chaves não editadas, inclusive opções de mods e atalhos. A roda do mouse ajusta o campo numérico sob o cursor em uma unidade por evento. Abaixo do mínimo, o campo volta ao padrão do jogo.

O painel Social usa a sessão Dome para consultar amigos, buscar perfis por handle, enviar convites e
responder a solicitações. A conversa flutuante acompanha o recolhimento do painel. O Socket.IO usa
WebSocket com fallback para polling, entrega novas mensagens e dispara a atualização da lista de amigos.
O chat envia por HTTP e mescla as mensagens com o histórico por ID. A presença acompanha o status
escolhido no painel e o lançamento e encerramento do jogo. O launcher volta a consultar o histórico
ao reconectar e mantém consultas periódicas enquanto o socket está indisponível.

A contagem de mensagens não lidas usa `social-nao-lidas.sqlite` na pasta de dados e é restaurada por
perfil Dome. A abertura da conversa limpa a contagem daquele amigo.

Transferências pontuais de instâncias personalizadas saem do chat e aparecem na aba Pedidos. O envio
abre a revisão de arquivos e pastas antes do aceite. O destinatário acompanha o progresso na janela,
e o launcher recupera pedidos pendentes e pacotes prontos após reconectar ou reabrir. Envios
interrompidos pedem nova revisão. O recebimento usa os recibos do núcleo para repetir uma confirmação
remota sem criar cópias adicionais.

Instâncias compartilhadas têm gestão no painel Social. O menu da instância na Biblioteca abre a
revisão de publicação para amigos. Na revisão, a versão anterior define a seleção inicial e as
diferenças exibidas. Os convites podem ser diretos ou por link, e a lista acompanha o evento
`social:compartilhamentos:atualizar`. Quem recebe pode instalar ou atualizar uma cópia vinculada
após revisar os arquivos e confirmar conflitos. O vínculo preserva o identificador local. A atualização
cria um backup e a saída preserva a cópia local. URLs de convite recebidas na linha de comando
preenchem o convite assim que a sessão social fica disponível. Com a janela aberta, outra execução
entrega o link à mesma janela e encerra. O convite ainda exige confirmação explícita.

O chat instala a versão de modpack anunciada na atividade do amigo. Modrinth e CurseForge usam
o mesmo instalador do Explorar e criam uma instância com o sufixo `(social)`. Modpacks Dome mantêm
o vínculo e o nome do projeto. O launcher mostra o progresso no chat e atualiza a Biblioteca ao concluir.

O empacotamento GPUI declara `domelauncher://` para o instalador e para a integração do
AppImage com o desktop. O formato Debian declara a associação no atalho instalado.

O perfil próprio permite editar nome e handle, além de bio, avatar, banner, emblemas ordenados e
favoritos de instâncias e capturas. As imagens selecionadas têm prévia local. A galeria de edição
lê os diretórios `screenshots` das instâncias em páginas de 12. Fora da edição, Ver todas abre a
mesma galeria local e Ver favoritas volta ao mosaico de capturas publicadas. Favoritos publicados
em outro computador continuam selecionados até serem removidos explicitamente.

As alças de edição reordenam as quatro seções conforme o arrasto cruza o centro da seção de destino.
Os comentários ficam depois das seções. A ordem do próprio perfil é gravada em `perfil-gpui.sqlite`
ao salvar a apresentação. Cada perfil Dome tem sua própria ordem neste dispositivo.

A coleção de Favoritos GPUI usa `favoritos-gpui.sqlite` na pasta de dados. A coleção de visitante e as
coleções autenticadas têm chaves distintas. A transferência de favoritos novos do visitante para o
perfil é feita em uma única transação, com alterações de rede pendentes até confirmação pela DomeAPI.
Os favoritos podem ser adicionados pelo Explorar, filtrados, movidos para grupos e removidos.

Em Desempenho, use o mesmo controle de RAM global e por instância. Configure primeiro
o máximo porque o GPUI recalcula a posição do controle ao definir o mínimo de 512 MB.

Na troca de versão de conteúdo instalado, a grade tem três colunas e duas linhas por página.
Abrir as notas pelo número da versão preserva a seleção, a página e o arquivo instalado.

Na revisão da fila, mostre as dependências sob cada projeto que as exige e mantenha o
plano de download sem duplicações. Fechar durante a consulta invalida a resposta pendente.

Nas listas de conteúdo, sincronize o indicador com o mesmo ScrollHandle usado pela roda.
Durante o arraste, acompanhe o ponteiro mesmo fora do trilho. Use a animação para teclas
e cliques no trilho, preservando a paginação automática ao aproximar-se do fim.

Na busca de conteúdo da instância, compartilhe as abas e categorias com os instalados.
A posição e a paginação pertencem à lista de resultados, sem deslocar o cabeçalho.

No conteúdo instalado, mantenha a busca, as categorias e os títulos das colunas fora da
rolagem das linhas. Os ícones embutidos pertencem à carga da categoria de cada instância.

Na aba Conteúdo, mantenha separadas as marcações manuais e as dependências derivadas.
Selecionar todos afeta os resultados visíveis. As ações em lote incluem também os marcados
fora do filtro e todos os mods dependentes, inclusive indiretos.

Na aba Logs, mantenha a lista, o diagnóstico e o conteúdo com rolagem independente. Só exiba
o resultado da leitura mais recente e copie o arquivo completo, preservando as quebras de linha.

Na aba Servidores da instância, consulte o status sob demanda e preserve o resultado ao recarregar
a lista. Identifique o servidor pelo endereço e pela porta, inclusive na remoção da porta padrão.

Na aba Mundos, use a contagem real de bytes e o progresso da consulta atual. A exclusão
requer confirmação e só aceita diretórios de mundos diretamente dentro de saves, com level.dat.

Na seleção múltipla, exportar e mover seguem a ordem dos cliques. Remarcar uma instância
a coloca no fim da seleção. Selecionar todas inclui itens ocultos pela busca e grupos recolhidos.

A fila de exclusões recebe o progresso do serviço de instâncias, reserva cada ID uma só vez
e processa os lotes em ordem. Uma falha interrompe o lote atual e mantém o aviso até a dispensa.
O aviso de sucesso desaparece em cinco segundos. A exportação mostra o caminho de cada pacote
e aguarda o fechamento do aviso antes de continuar. Nomes repetidos recebem um sufixo numérico.

O menu de três pontos da barra usa a instância do gerenciador enquanto ele está aberto.
Editar instância seleciona o nome atual. Enter salva e Escape cancela. O ícone é salvo
separadamente no editor. Na Biblioteca, o menu de contexto mantém exportação e compartilhamento.

Na barra inferior, mostre a outra partida com acesso direto ou a lista quando houver duas ou mais
outras partidas. Ao trocar de instância, ofereça Cancelar, Iniciar junto e Encerrar e iniciar.
Só inicie a próxima após confirmar o encerramento da anterior quando essa opção for escolhida.

No Início, Volte a jogar consulta o primeiro servidor e o primeiro mundo das seis instâncias
jogadas mais recentemente. Os cartões de instância sem mundo ou servidor vêm depois deles.
O estado dos servidores visíveis é atualizado a cada 30 segundos enquanto o Início está aberto.
A mensagem do servidor usa os componentes do Minecraft quando disponíveis, com cores e estilos
herdados, códigos legados e até duas linhas visíveis.
Um clique no cartão abre o gerenciador da instância. Jogar e Mais opções não propagam o clique
para o cartão. Jogar nesta seção nunca deve encerrar uma partida.
O arquivo `volte-a-jogar.json` na pasta de dados guarda a chave e a data da partida ocultada.
Uma nova partida na mesma instância volta a habilitar o cartão.

No Início, a Biblioteca reserva altura suficiente para alinhar seu cabeçalho a 24 px do topo da área
de conteúdo. Com muitas instâncias, o cabeçalho permanece visível enquanto os cartões continuam
rolando. As áreas roláveis GPUI usam `interface/rolagem.rs` para animar o movimento da roda do mouse.
A Biblioteca guarda em `biblioteca.json`, na pasta de dados do launcher, o modo grade ou lista,
a ordenação, o sentido, os grupos e o estado recolhido de cada grupo. Arrastar uma instância além do centro de
outra ativa a ordem manual e preserva na sequência as instâncias ocultas pela busca.
Arraste o título para reordenar grupos. Excluir um grupo mantém as instâncias em outro grupo.
O menu de contexto do cartão ou do cabeçalho ativa a seleção múltipla. A barra permite mover,
exportar ou excluir as instâncias. Só a exclusão das instâncias confirmada no diálogo apaga arquivos.
O clique direito no espaço vazio permite criar um grupo ou instância, importar, atualizar a
Biblioteca e alternar a visualização. O cartão de uma instância comum abre a troca de versão
com o mesmo formulário de Minecraft e loader dos ajustes. Para modpacks do Modrinth e CurseForge,
o menu oferece a troca do pacote e a publicação de análise pelo perfil social conectado.
O campo de análise usa até 2.000 unidades UTF-16, como o campo do Tauri.

A importação na Biblioteca e no primeiro acesso oferece arquivo Dome ou ZIP do CurseForge e
perfis de outros launchers. A busca automática verifica Prism Launcher, Modrinth e CurseForge.
O usuário pode apontar outras pastas e escolher os perfis. A cópia em lote registra o progresso
por identificador externo, inclusive quando dois perfis têm o mesmo nome. A Biblioteca mostra
o total importado e a primeira falha. A cópia deixa as pastas originais no lugar.

Explorar consulta os catálogos Modrinth, CurseForge e Dome. Explorar e Favoritos abrem o detalhe
na janela GPUI, com descrição, galeria, versões, changelog e conteúdo relacionado. Mods, resource
packs e shaders permitem escolher a instância e filtram as versões pelo ambiente dela. Modpacks
podem ser instalados como novas cópias. A instalação de Modrinth e CurseForge prepara o pacote e os
metadados em uma pasta temporária antes de publicar a instância, preservando o fluxo de cópias e a
reserva de nomes.

Na instância, Mods, Resource Packs e Shaders reaproveitam a leitura e a identificação por categoria
até sair da tela. O duplo clique abre a pasta da categoria. Arquivos identificados por hash oferecem
o atalho ao projeto e a troca de versão. O modal filtra pelo Minecraft e pelo loader da instância quando
aplicável, pagina as versões compatíveis e permite ler o changelog sem mudar a seleção. A instalação
valida os arquivos temporários antes de publicar a versão e só então relê a categoria alterada.

A troca de versões de modpacks instalados está disponível pelo menu da Biblioteca e pela aba da
origem na instância. A seleção começa na versão instalada e permite escolher um pacote que exige
outro Minecraft ou loader. A alteração preserva o ID, o nome e os dados pessoais da instância e
guarda um backup. Modpacks Dome pedem confirmação quando a atualização substituir arquivos
alterados localmente.

A lista de conteúdo instalado permite buscar por nome e ordenar por Nome, Ativo ou Versão.
Na terceira posição de Versão, os itens com atualização ficam primeiro. O Modrinth sugere a
publicação estável mais recente compatível com Minecraft e loader, com cache de seis horas em
`atualizacoes-conteudo-v1.sqlite`. Betas e alphas aparecem na troca manual. Pelo menu do item,
é possível atualizar uma publicação. Atualizar todos percorre as sugestões da categoria atual.
A operação confirma a identidade do arquivo antes de substituí-lo e mantém arquivos alterados
desde a consulta. O CurseForge continua com troca manual.

Em Adicionar conteúdo, a busca da instância usa sua versão do Minecraft e, para mods,
seu loader. Os resultados do Modrinth e CurseForge podem ser combinados. A escolha de
uma única fonte habilita filtros de inclusão e exclusão por categoria. A busca mantém
consulta, filtros, seleção e rolagem ao voltar da página de um projeto. Cada cartão
permite instalar diretamente. A fila fixa permite revisar os arquivos, dependências
e falhas da seleção antes de confirmar.

A busca geral do Explorar filtra por fonte, versão de Minecraft, loader, categoria e
ordenação. A paginação mantém o deslocamento de cada catálogo. Projetos correspondentes
do Modrinth e CurseForge aparecem no mesmo cartão.

A aba Servidores do Explorar combina os catálogos Dome e Modrinth, com busca, filtros, paginação
e recuperação de falhas por fonte. Os cartões oferecem cópia do IP, adição à lista da instância e
entrada no servidor com uma seleção de versões compatíveis. Para servidores com modpack, o launcher
reutiliza uma instância parada com o mesmo projeto e a mesma versão. Se precisar instalar, grava os
metadados da versão exigida numa nova instância antes de abrir o jogo. A aba usa a rolagem suave do
Explorar.

Projetos usa a sessão Dome para listar modpacks próprios, servidores Java e a fila de moderação.
O editor tem cinco etapas de criação e permite salvar apresentação e descrição, preparar versões
de uma instância elegível ou de um arquivo .dome, enviar para análise e retirar ou excluir publicações.
A moderação envia a revisão lida da API. O editor de descrição GPUI oferece uma barra de formatação,
edição em Markdown e prévia com imagens e vídeos. Os anexos são inseridos na posição do cursor.
Os ícones Lucide da barra ficam em `assets/editor-lucide.json`. O alinhamento de títulos e
parágrafos usa o atributo HTML `align` da versão Tauri e aparece na prévia e na descrição publicada.
Em `projetos/descricao`, o editor visual usa `StyledText` e `EntityInputHandler`. O documento mantém
o Markdown original e mapeia os bytes do texto exibido para a fonte. A seleção do sistema usa UTF-16.
Cada linha usa seu próprio layout para calcular o cursor, o clique e a seleção. Títulos, listas,
citações, negrito, itálico e links têm estilos durante a edição. Os marcadores de lista e citação
ficam fora do texto selecionável e são preservados na fonte ao editar o conteúdo de um item.
Cada anexo ocupa uma posição de objeto no texto. A cópia recupera a referência original. Alterar
largura, alinhamento ou link grava HTML compatível com o Tauri. A largura vai de 32 a 1600 px.
O editor interpreta tabelas Markdown GFM e mantém os separadores na fonte. Tab e Shift+Tab
navegam entre as células. Tab na última célula cria uma linha. Mantenha os atalhos no contexto
`TabelaDescricao` para que o foco continue no editor. Ao testar, digite uma frase com espaços
no fim da primeira célula, avance até a última e crie uma linha. Confira o Markdown ao voltar
da prévia. Na etapa Informações,
Editar ícone abre o catálogo de assets/catalogoIcones.json. O modal combina fundos e símbolos, sorteia
combinações e importa uma imagem para o projeto.

O botão Reportar problema abre o formulário nativo. A prévia confirma o perfil Dome e o
ambiente. O jogador pode escolher uma instância, conferir os logs sanitizados e desmarcar
o envio de logs. O modal aceita anexos pelo seletor e por arrasto e mantém a mesma referência
nas tentativas de confirmar o envio. No GPUI, as imagens e os vídeos aparecem entre os trechos de
texto no ponto escolhido. É possível reproduzir o vídeo no formulário e desfazer a remoção de um anexo.

A aba Skins renderiza os arquivos glTF clássico e slim originais na janela GPUI, com zoom, rotação
e as animações do modelo em repouso e ao clicar. O editor usa os serviços Minecraft de cosméticos,
salva a biblioteca em `skins-gpui.sqlite` e guarda a última prévia por UUID. As nove skins padrão são
compartilhadas com a interface de referência. Ao abrir a aba, a coleção GPUI pode importar a
biblioteca local do Tauri do WebKitGTK no Linux ou do WebView2 no Windows. A importação preserva
as skins e os nomes já gravados no GPUI e descarta duplicatas pelo PNG e pelo modelo. Abrir a aba
de novo depois de remover uma skin mantém a remoção. Valide envio de PNG e seleção de capa com
uma conta de teste antes de declarar paridade nesse fluxo.

Execute `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`
e `cargo test --locked --all-targets`. Para validar o gerador de manifesto, execute
`bun test scripts/tests/manifesto-atualizacao.test.mjs`.

### Empacotamento GPUI

Use Cargo Packager 0.11.8 com a configuração em `Cargo.toml`. Compile em Ubuntu 24.04
para distribuir Debian e AppImage e no Windows para o NSIS. No Linux x86_64, o script
`bash scripts/empacotar-gpui-linux.sh` compila o executável e prepara os dois pacotes.
No Windows, execute `cargo build --release --locked --manifest-path Cargo.toml` e
`cargo packager --release --manifest-path Cargo.toml --formats nsis`.
Os instaladores saem em `target/bundle`. A janela de login no Windows requer
o runtime WebView2.

A atualização interna GPUI aceita apenas o pacote AppImage no Linux e o instalador NSIS no Windows.
O AppImage atualiza o arquivo em uso e oferece Reiniciar depois da instalação. Os formatos sem
atualização interna, como Debian, continuam sendo atualizados pelo instalador.

O Cargo Packager recebe a chave existente por `CARGO_PACKAGER_SIGN_PRIVATE_KEY` e
`CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`. Gere `latest.json` com
`scripts/gerar-manifesto-atualizacao.mjs` a partir dos instaladores assinados da tag
`gpui-vX.Y.Z`. Os artefatos da atualização usam essa tag. Ao publicar, o manifesto
consultado pelo GPUI fica no canal `gpui-latest`. As tags `vX.Y.Z` e o manifesto do Tauri
seguem com o contrato anterior.

## Referência da versão Tauri

As seções a seguir descrevem o aplicativo da Dev-Tauri e seus contratos para a migração. Os caminhos
`src-tauri/` e os comandos de bundle destas seções referem-se àquela branch.

## Produto e documentação

Launcher desktop de Minecraft com React 19, TypeScript e Vite na WebView, e Rust/Tauri 2 para operações nativas.
Windows e Linux são os alvos atuais de release.

- `README.md` é para jogadores: recursos, requisitos, downloads e suporte. Mantenha apenas um link curto
  para documentação técnica; não acrescente arquitetura e instruções internas ali.
- Mantenha em `docs/` somente `AGENTS.md` e `API.md`. Arquitetura, manutenção e release ficam neste guia;
  contratos e fluxos remotos ficam na `API.md`.
- Atualize os documentos junto das mudanças. Diferencie regra desejada, implementação e comportamento testado.
  Não registre disponibilidade de produção como fato permanente.

## Mapa do código

| Caminho | Responsabilidade |
| --- | --- |
| `src/App.tsx` | Composição, navegação e atualização do aplicativo |
| `src/hooks/useLauncher.ts` | Estado principal e integração via `invoke` |
| `src/types.ts` | Contratos compartilhados do frontend |
| `src/components/`, `src/pages/instance/` | Interface e telas da instância |
| `src/components/PerfilComunidade.tsx` | Perfil próprio, personalização, atividade, biblioteca e galeria local |
| `src/components/SocialSidebar.tsx` | Sessão social, amigos, chat, presença e transferências |
| `src/components/social/`, `src/lib/` | Componentes sociais, tipos e utilitários |
| `src/stores/` | Estado de criação/importação de instâncias |
| `src-tauri/src/main.rs`, `src-tauri/src/lib.rs` | Entrada e declaração dos módulos |
| `src-tauri/src/aplicacao/bootstrap.rs` | Inicialização Tauri e registro em `generate_handler!` |
| `src-tauri/src/aplicacao/` | Instâncias, conteúdo, importação/exportação, downloads e lançamento |
| `src-tauri/src/comandos/` | Comandos Tauri por domínio |
| `src-tauri/src/launcher.rs` | Modelos, estado, contas e persistência protegida |
| `src-tauri/src/auth.rs`, `src-tauri/src/auth_sisu.rs` | Autenticação Microsoft/Minecraft |
| `src-tauri/src/discord_social.rs` | OAuth Discord com PKCE |
| `src-tauri/src/comandos/social_launcher.rs` | HTTP da DomeAPI e transferência de pacotes |
| `src/components/modpacks/`, `src/services/modpacksDome.ts` | Projetos, publicações e versões da fonte Dome em beta |
| `src-tauri/src/comandos/modpacks_dome.rs` | HTTP, sessão protegida e instalação de pacotes públicos `.dome` |
| `src-tauri/tauri.conf.json`, `src-tauri/capabilities/` | Bundle, CSP, updater e permissões |
| `vite.config.ts` | Build e configuração social pública |
| `.github/workflows/` | Validação e publicação |

## Inicialização

`index.html` e `public/inicializacao.css` mostram um skeleton da tela inicial até React carregar as instâncias e a conta. A leitura das instâncias
usa uma tarefa bloqueante fora da thread da janela. `LauncherState::new()` carrega apenas os dados necessários para
o primeiro uso; a migração de pastas auxiliares e capas antigas do Modrinth é solicitada pela interface depois da
primeira carga e, ao terminar, atualiza a lista de instâncias. A verificação de jogos abertos também roda fora da
thread da janela e consulta comandos e diretórios só dos processos Java. Telas fechadas, notícias e editor de ícones
antigos são carregados sob demanda; o painel social é carregado após a primeira leitura. Preserve essa ordem para
não atrasar a janela.

No desenvolvimento, o Vite prepara os módulos da tela inicial antes da primeira navegação. O monitoramento ignora
`testing/`, `output/`, `dist/` e `src-tauri/`. O Tailwind busca classes em `src/` e `index.html`.
 Os dados dos ícones
pixelados usados pela interface ficam reunidos em `src/assets/dadosIconesPixelados.json`, evitando uma requisição por
ícone na WebView. O DevTools pode ser aberto manualmente quando necessário; ele não abre junto com a janela.

A Biblioteca consulta os metadados do modpack quando o menu da instância é aberto. A verificação das
alterações nos arquivos continua nos fluxos que precisam desse resultado, como o gerenciador da instância.
O relógio do tempo jogado atualiza apenas o rótulo da sessão ativa, e a verificação periódica de jogos
preserva o estado da interface enquanto a lista de processos ativos é a mesma.

Em sessões Linux Wayland, o launcher inicia o WebKitGTK sem DMA-BUF para evitar blocos pretos na
interface. A variável é definida antes da primeira WebView, desde que o ambiente não a tenha definido.

A barra de jogo mantém a ação central. Com três ou mais instâncias abertas, o contador abre uma lista
de todas as execuções e oferece encerramento por instância. Se duas estiverem abertas e a barra mostrar
uma terceira instância parada, a lista também fica disponível para dar acesso às duas execuções.

O Início usa `Activity` para preservar estado e DOM ao navegar, pausando efeitos e consultas enquanto está oculto.
Ao voltar, Novidades e Volte a jogar consultam os dados sem esvaziar os cartões, reiniciar o carregamento ou
repetir animações de entrada.
Listas iguais preservam as referências; falhas de uma fonte mantêm os últimos dados daquela fonte e respostas
anteriores à navegação são ignoradas. Resultados vazios bem-sucedidos removem itens que deixaram de existir.
Remover um cartão de Volte a jogar filtra o conteúdo já carregado, sem reler mundos e servidores.
A remoção guarda a última partida da instância junto da chave do cartão. O item permanece oculto nessa partida,
inclusive após reabrir o launcher, e volta a ficar elegível quando a instância for iniciada novamente.
Ocultações antigas que guardavam apenas a chave expiram na migração, pois não registravam a partida associada.
Com o Início aberto, recuperar o foco da janela ou voltar à visibilidade também relê mundos e servidores,
mesmo sem mudança na lista de instâncias. Isso permite incorporar servidores salvos durante uma partida.
Essa seleção ainda usa o primeiro servidor salvo por instância; não acompanha qual foi acessado dentro do jogo.
`bun run verificar:inicio` exercita a navegação real do App com IPC simulado no navegador; não substitui
conferir os serviços e os arquivos locais na janela nativa.

## Ambiente e comandos

Use Bun, nunca npm. Consulte `package.json` antes de inventar scripts. A CI usa Bun 1.3.5 e Rust 1.99.0
com `rustfmt` e `clippy`. No Windows, tenha WebView2 e ferramentas C++ necessárias ao Rust/Tauri. No Linux,
tenha os pacotes de desenvolvimento do WebKitGTK 4.1 (`libwebkit2gtk-4.1-dev`) além de `librsvg2-dev`,
`libgtk-3-dev` e `patchelf` para empacotar. O WebKitGTK também usa o GStreamer para áudio. Se `gst-inspect-1.0 autoaudiosink` não encontrar
o elemento, instale `gst-plugins-good` no Arch/CachyOS ou `gstreamer1.0-plugins-good` no Debian/Ubuntu.
Execute na raiz do launcher:

```powershell
bun install --frozen-lockfile
bun run dev
```

`bun run dev` abre o Tauri; `bun run vite` inicia somente o frontend e não valida IPC, disco ou login nativo.
`bun run tauri:build` gera o bundle. Variáveis públicas podem ficar em `.env.local`; veja a `API.md`.
Não coloque segredos em código, exemplos, logs ou no bundle.

A biblioteca Rust usa somente `rlib` porque os alvos atuais são desktop. `main.rs` gera o contexto Tauri e
o passa para `aplicacao::bootstrap::run`; mantenha a incorporação dos assets nessa entrada para evitar recompilar
o backend inteiro quando apenas a interface mudar. Uma futura implementação mobile deverá rever os tipos
de biblioteca e a entrada exigida pelo Tauri.

## Convenções de implementação

- Responda e escreva comentários em português do Brasil. Use nomes em português quando coerente, preservando
  identificadores públicos e contratos existentes.
- Ao criar pastas, use nomes convencionais reconhecidos por temas de ícones: `components`, `services`,
  `hooks`, `utils`, `assets`, `store` e `routes`. Não renomeie pastas existentes só para uniformizar.
- Prefira funções curtas, cláusulas de guarda, composição e módulos coesos. Evite duplicação, arquivos gigantes
  e abstrações especulativas. Não reformate arquivos sem relação com a tarefa.
- Use quatro espaços e linhas de até 120 caracteres no código novo quando compatível com o formatador.
  Preserve o resultado exigido por `cargo fmt`.
- Tipos devem representar o contrato real. Evite `any` e casts que escondam incompatibilidades.
  Diferencie campo ausente, `null` e lista vazia.
- Documente APIs públicas quando o uso não for evidente, explicando quando usá-las: rustdoc no Rust,
  JSDoc/TSDoc no TypeScript e KDoc se houver Kotlin. Evite comentários que apenas repitam o código.

## Interface

O canto superior esquerdo do painel de conteúdo usa o mesmo raio de 41 px do skeleton para manter
a curva na junção da barra superior com o menu lateral durante a inicialização e a navegação.

- Reaproveite componentes, fontes, ícones pixelados e assets existentes; preserve a identidade Minecraft.
- Evite cabeçalhos autoexplicativos, textos redundantes e controles com funções ambíguas.
- Diferencie carregamento, vazio, erro e sucesso, com mensagens úteis e sem dados sensíveis.
- Separe conteúdo rolável de cabeçalhos/rodapés opacos que não encolhem. Reutilize
  `AreaRolagemPersonalizada` quando apropriado; verifique sobreposição e a janela mínima em `tauri.conf.json`.
- Confira foco, teclado e feedback dos controles. Remova listeners, timers e conexões no cleanup dos efeitos.
- Preserve sanitização de HTML/Markdown externo e carregamento sob demanda de telas.
- Valide assets em produção: caminhos aceitos pelo Vite podem falhar no bundle ou na CSP.

O painel social mantém o botão de recolher/abrir, a lista, os compartilhamentos e o chat montados ao alternar
o recolhimento. O botão permanece no canto inferior direito, inclusive durante a animação.
A largura interna acompanha a largura animada do contêiner; não altere as duas larguras de forma independente.
O cabeçalho exibe o botão Social apenas em larguras abaixo de 1280 px, quando o painel funciona como gaveta.
O indicador de instalação de instâncias fica no canto inferior direito da área principal e reserva espaço para a gaveta aberta.
Preserve a aba selecionada e não refaça consultas por essa alternância.
`bun run verificar:recolhimento-social` exercita esse comportamento com sessão, IPC e Socket.IO simulados,
incluindo amostras durante a animação, cliques rápidos, duas resoluções, visitante e drawer.
Não substitui conferir a janela nativa com uma sessão real.

## Tauri, segurança e dados locais

Ao alterar um comando:

1. Implemente no domínio correspondente com `#[tauri::command]`.
2. Registre em `src-tauri/src/aplicacao/bootstrap.rs`; o registro atual não fica em `lib.rs`.
3. Atualize `invoke` e tipos de entrada/saída. Confira camelCase no IPC e serialização `serde`.
4. Valide IDs, caminhos, URLs e limites no Rust, mesmo que a interface também valide.
5. Revise capabilities/CSP somente se necessário, concedendo o mínimo de acesso.

Resolva alvos a partir da raiz permitida antes de apagar, mover ou extrair. Rejeite travessia de diretórios
e escapes por links. Não confie em caminhos de arquivos compactados, metadados de modpacks ou parâmetros da WebView.
Preserve a proteção DPAPI de contas/sessões no Windows; não reintroduza tokens em `localStorage`.
Não registre tokens, códigos OAuth ou URLs com token de download. Mantenha HTTP autenticado no Rust,
ressalvado o Socket.IO social já existente no frontend.

Use `spawn_blocking` para ZIP e I/O síncrono pesado. Evite segurar mutexes durante rede ou trabalho demorado.
Propague erros de rede/disco; só confirme conclusão após finalizar a operação. Trate arquivos parciais
e limpeza temporária explicitamente.

## Downloads e instâncias

`create_instance` reserva uma pasta exclusiva com sufixo numérico quando o nome normalizado já existe,
inclusive em criações simultâneas, e retorna o ID efetivamente criado. Instalações subsequentes de modpacks
devem usar esse retorno. Editar o nome na interface altera apenas `instance.json`, preservando a pasta e o ID
para evitar renomeações de diretórios bloqueados pelo jogo ou por outros processos.

Pelo Explorar, modpacks podem ser instalados novamente, inclusive na mesma versão. Modrinth/CurseForge usam
`create_instance` com `copiaModpack: true`; a publicação local da fonte Dome usa a mesma reserva de nomes.
Cada cópia recebe nome e pasta no padrão `LostSMP`, `LostSMP (1)`, `LostSMP (2)`, considerando nomes exibidos
e pastas ocupadas, inclusive instalações parciais ou simultâneas. Caracteres inválidos para pastas são adaptados.
Trocar versão a partir de uma instância continua operando somente naquela instância.
Na página do projeto, o selo `Instalada` considera todas as instâncias do mesmo projeto e fonte, inclusive
cópias renomeadas. O selo não bloqueia novas cópias; em uma troca de versão, somente a versão já instalada
na instância escolhida bloqueia a ação. A indicação é consultada novamente após concluir uma instalação.

O nome exibido pode ser salvo pelo botão Salvar ou por Enter; Escape cancela a edição. Renomear a pasta não
altera esse nome. A leitura das instâncias atualiza o ID e o caminho quando uma pasta é renomeada externamente.
`bun run verificar:copias-modpacks` exercita Explorar e edição com IPC simulado nas três fontes; os testes Rust
conferem reserva simultânea, publicação de cópias e persistência após renomear pastas. Não substituem instalar
um pacote remoto e abrir o jogo na janela nativa.

A exclusão de instâncias exige confirmação e continua em segundo plano. O progresso percentual e erros aparecem
em um indicador compacto, inclusive após navegar para outra aba. Exclusões adicionais aguardam em fila.

Mods, Resource Packs e Shaders mantêm suas listas
carregadas enquanto o gerenciador daquela instância estiver montado. Voltar a uma categoria ou à aba Conteúdo
reutiliza os dados e a consulta que ainda estiver em andamento. Cada categoria tem seu indicador de carregamento;
uma resposta de outra categoria não deve ocultar a carga atual. Importações e instalações relêem a categoria
alterada; trocar o modpack invalida todas. Fechar a instância ou abrir outra encerra esse reaproveitamento.
A ação Trocar versão do conteúdo instalado fica centralizada no rodapé do modal, inclusive na janela mínima.
Duplo clique em Mods, Resource Packs ou Shaders abre a pasta correspondente da instância;
um clique simples continua apenas selecionando a categoria.
As abas Curseforge/Modrinth/Dome e Servidores permanecem montadas depois da primeira abertura até fechar
a instância. Cada versão consultada em Mods conserva sua lista e a consulta pendente ao alternar abas.
Os servidores preservam lista, status Online/Offline, MOTD, jogadores e ping; verificar manualmente continua
atualizando o servidor. Reabrir a instância descarta esses dados; trocar o modpack renova as consultas da origem.

As sugestões de atualização de conteúdo no Modrinth consideram somente publicações release.
Betas e alphas permanecem na escolha manual. O cache antigo de sugestões deve ser revalidado.

A identificação de mods externos usa `aplicacao/identificacao_mods.rs`: SHA-512 no Modrinth e fingerprint exato
no CurseForge, incluindo desativados e arquivos renomeados. Preserve a verificação de todos os lotes, a distinção
entre arquivo desconhecido e falha de rede e o bloqueio de download para terceiros. O módulo
`cache_identificacao_mods.rs` persiste assinaturas e identificações por instância, invalidando por tamanho/datas.
Não recalcule hashes nem consulte a rede para arquivos sem mudanças e resultados ainda válidos. Respeite o
limite global de quatro consultas, a expiração dos resultados negativos e a gravação atômica do cache.
Vínculos confirmados não expiram por tempo. A leitura local do conteúdo restaura projeto/fonte/versão pelo
registro nativo, independentemente do cache da interface; substituir o JAR invalida a restauração.

Na lista de conteúdo instalado, o evento nativo de arraste copia arquivos `.jar` para `mods` ou `.zip` para
`resourcepacks`/`shaderpacks`, conforme a categoria aberta. A importação preserva a origem, recusa arquivos inválidos
e nomes já existentes (inclusive a variante desativada) e informa resultados parciais. Use criação exclusiva e remova
o arquivo parcial em caso de erro, sem depender de links físicos do sistema de arquivos.
A lista recarrega após a cópia; respostas antigas de identificação e atualização não devem substituir uma carga
mais recente. Nome, Ativo e Versão
alternam a direção da ordenação. Ícone e nome abrem a página interna quando há projeto e fonte identificados.
Em Versão, o terceiro estado coloca atualizações disponíveis primeiro, mantendo o texto Versão e usando o ícone
de recarregar no lugar da seta de ordenação. A coluna mostra somente setas opostas para trocar a versão, sem fundo e com borda visível
apenas no hover. A versão atual permanece no nome acessível e nos detalhes do conteúdo.
O botão usa a cor de destaque quando há atualização.
A tela de instância fica centralizada com largura máxima de 1600 px.
No modal de troca, a aba Changelog fica visível desde a abertura e consulta
a versão selecionada. Clicar no número de outra versão continua abrindo suas notas sem alterar a seleção.
Nas páginas de projetos, os cartões somente selecionam a versão.
A seleção é indicada somente pela cor do cartão; o selo INSTALADA fica no canto superior direito.
A numeração da versão, o Minecraft suportado e o loader usam blocos separados dentro do cartão.
Loader fica abaixo de MC. Projetos usam duas colunas por quatro linhas (8 versões por página).
O painel de instalação do conteúdo permanece à direita da grade, inclusive em janelas menores,
e acompanha a rolagem da página sem descer abaixo das versões nem criar rolagem interna.
O modal Trocar versão usa três colunas por duas linhas, com seis versões por página.
A troca de página preserva a versão selecionada e não refaz a consulta remota.
O modal confere Minecraft e loader também nos metadados retornados, além dos filtros enviados à plataforma.
A ausência dos textos de apoio não muda a compatibilidade nem a ordem de instalação: o arquivo anterior
só é removido após instalar o novo com sucesso; falhas preservam o anterior.
As abas Changelog e Mods (modpacks) ou
Dependências (mods, texturas e shaders) ficam acessíveis diretamente e consultam a versão selecionada,
sem botões adicionais nos cartões. Dependências podem incluir mods, texturas e shaders; itens opcionais são identificados.
A aba Mods dos modpacks usa cartões em até três colunas, reduzindo para duas ou uma conforme a largura
disponível do painel. Nome, arquivo e versão longos não podem alargar a grade.
Na origem do modpack instalado, clicar no nome de um mod identificado abre sua página interna usando a fonte
do próprio mod, inclusive quando difere da fonte do pacote. O nome não fica sublinhado, inclusive no hover.
O restante do cartão não inicia navegação ou instalação.
Voltar preserva a instância, a versão consultada e a lista já carregada; arquivos sem projeto identificado continuam como texto.
Na lista de instâncias para instalação de conteúdo, a seleção usa o destaque verde original e as demais
opções têm fundo neutro, com menor opacidade nas incompatíveis. Falhas de consulta continuam visíveis.
Todas as Versões fica acima das instâncias, inclusive durante a busca, e mostra versões de qualquer
Minecraft/loader, incluindo arquivos sem download. Nesse modo a instalação fica desativada; escolher uma
instância restaura o filtro e as regras de instalação.
Sem correspondência da versão instalada, informe
a falha de identificação; nunca use as notas da versão mais recente como substituição.
Instalação, download e troca de versão mostram o percentual nativo, com fases e unidades concluídas;
não simule avanço por tempo. A barra inferior existente no App atende também a tela da instância, com Jogar/Login/Encerrar
centralizado em fonte Minecraft e opções no canto direito. A lista reserva espaço para o rodapé.
Somente o botão principal e as opções interceptam cliques:
texto, laterais e padding do rodapé não podem interceptar cliques nos elementos que estão atrás.
A aba Mundos usa a soma recursiva real dos arquivos e mostra falha de leitura separadamente do estado vazio.
Os indicadores dos cabeçalhos ocupam um espaço fixo; alternar a ordenação mantém a posição do texto e a altura
do cabeçalho, sem remontar a lista nem consultar novamente o conteúdo. A verificação amostra essa transição por quadro.

Em Adicionar conteúdo, clicar no nome abre a página interna do projeto, preservando a instância de origem.
O restante do cartão marca o conteúdo para instalar depois; abrir o projeto não altera essa seleção.
O histórico guarda a instância e o contexto da visita: modo, busca, fonte, categorias, ordenação, resultados,
seleção e rolagem. Voltar e avançar restauram esse contexto, inclusive após visitar outra instância ou tela.
Somente o gerenciador visível pode interceptar a navegação interna; o gerenciador oculto na página do projeto
não deve consumir o clique em Voltar. O fluxo de Adicionar conteúdo também ocupa uma entrada no histórico.

Explorar permanece montado com `Activity` ao abrir um projeto. Voltar preserva pesquisa, filtros,
resultados e paginação, sem repetir a busca concluída. Cartões de modpacks visíveis consultam a publicação
selecionada pela instalação direta e mostram sua versão e a versão principal do Minecraft.
A consulta usa a mesma fonte e ordenação da página do projeto, com cache temporário por fonte e projeto.
`verificar:inicio` cobre o retorno no App e `verificar:copias-modpacks` confere a informação nas três fontes.

A aba Configuração também aparece em instâncias Vanilla.
Ela oferece a seção Versão e Loader, no mesmo componente recolhível de Desempenho e Opções do Minecraft.
Os três campos são Versão do Minecraft, Loader e Versão do Loader, com um único botão Alterar.
A seção carrega as versões na primeira abertura e preserva escolhas e consultas ao recolher e expandir.
Vanilla mantém Versão do Loader desativada. Sem mudança nos campos, Alterar permanece desativado.
O seletor de Minecraft respeita Mostrar Snapshots (`show_snapshots`) das configurações globais,
como a criação de instâncias: release sempre aparece, snapshot somente quando habilitado.
A versão atualmente instalada continua visível mesmo se o filtro global a ocultaria.
O aviso é curto, informa a prioridade de canais e a desativação de mods, sem o trecho sobre mundos e backup.
A aplicação prepara backup e atualiza os mods reconhecidos com prioridade
Estável → Beta → Alpha, escolhendo o mais recente dentro do canal compatível com Minecraft e loader.
Mods sem identificação ou versão compatível ficam na instância como `.jar.disabled`; os que já estavam
desativados conservam esse estado, reconciliado por identidade depois de instalar todas as dependências.
Cada mod tem até três tentativas de preparação; falhas persistentes preservam a instância anterior.
A publicação só ocorre com o jogo fechado. Migração e troca de modpack compartilham a reserva da instância.
O backup fica na mesma unidade, em `.dome-backups-instancias` dentro da raiz de instâncias. Após ativação
bem sucedida, mantenha somente o backup mais recente da mesma instância. Não apague backups legados automaticamente.
`aplicacao/migracao_instancias.rs` concentra preparação, identificação, desativação e publicação;
`aplicacao/mods_migracao.rs` concentra a preferência por estabilidade, sem alterar a seleção de instalações comuns.
`bun run verificar:alteracao-ambiente` exercita os três campos nas quatro origens, preservação das escolhas ao
recolher a seção sem nova consulta, releitura de conteúdo, falhas e Vanilla em 960×640 com IPC simulado.
Os testes Rust cobrem seleção de versões,
paginação/filtro CurseForge com HTTP local, preservação de arquivos e restauração após falha de publicação.
Não substituem baixar mods remotos e abrir o jogo após uma migração real.
As seções Desempenho e Opções do Minecraft começam recolhidas; seus títulos abrem e fecham os controles,
preservando os campos e as edições em andamento ao recolher.
Distância de renderização e Limite de FPS oferecem listas com todos os valores inteiros aceitos pelo backend;
o limite de 260 FPS aparece como Ilimitado.
Escala da interface usa o mesmo seletor, de 0 (Automática) a 3, com validação também no backend.
A roda do mouse ajusta os campos numéricos, incluindo a passagem entre Padrão do jogo e o mínimo.
Salvar Padrão do jogo remove apenas a chave conhecida correspondente de `options.txt`.
`configuracoes_jogo.rs` lê as opções conhecidas de `options.txt` e salva somente os campos alterados,
preservando atalhos, opções de mods e chaves desconhecidas.
A gravação substitui o arquivo por uma cópia temporária e exige que o Minecraft da instância esteja fechado.
`bun run verificar:conteudo-instancia` exercita a interface em 960×640 e escala de 150%, com IPC e eventos Tauri
simulados; não substitui arrastar arquivos do Explorador para a janela nativa nem conferir as opções dentro do jogo.
`bun run verificar:changelog` exercita as quatro categorias de Modrinth/CurseForge e modpacks Dome com respostas
simuladas, incluindo notas completas, seleção preservada, HTML sanitizado, vazio e erro com nova tentativa.
`bun run verificar:paginacao-versoes` confere oito itens por página dos projetos, seis itens no modal,
reposicionamento de Loader abaixo de MC e preservação da seleção sem nova consulta, com IPC simulado.
`bun run verificar:compatibilidade-instancias` exercita a lista antes do clique, seleção sem nova consulta,
agrupamento por Minecraft/loader, falhas e respostas atrasadas com IPC simulado. Não substitui conferir a listagem
do projeto remoto na janela nativa.

`aplicacao/downloads_instancias.rs` prepara cliente, bibliotecas e assets com até 32 transferências simultâneas.
O cache fica em `pasta_dados_launcher()/cache/arquivos-minecraft` (`%APPDATA%\dome` no Windows,
`~/.local/share/dome` no Linux), com chave SHA-1 do manifesto ou URL sem hash.
Requisições simultâneas pelo mesmo conteúdo compartilham o download.

Preserve validação de tamanho/hash do cache, escrita temporária seguida de renomeação e cópias independentes
por instância. Não use hardlinks que propaguem alterações. Arquivos já instalados são conferidos por tamanho
quando disponível; isso não é uma auditoria completa de integridade.

O cache ocupa espaço adicional, não expira automaticamente e pode ser removido sem instalações em andamento.
Instâncias antigas não alimentam o cache retroativamente. Forge/NeoForge ainda dependem de instaladores externos.
O Forge 1.12 e 1.12.2 usa perfis com `minecraftArguments`: o launcher extrai o perfil e o JAR do instalador,
prepara as bibliotecas na criação e reaproveita o mesmo ajuste ao iniciar instâncias existentes. Nesses perfis,
algumas bibliotecas ficam no Maven do Forge e outras no repositório de bibliotecas do Minecraft.
Compare desempenho com mesma versão/conexão e cache vazio/preenchido; testes HTTP locais não comprovam velocidade real.

Na instalação de modpacks Modrinth e CurseForge, inclusive pelo painel social, leia o manifesto do arquivo
selecionado antes de criar a instância. Use as versões exatas do Minecraft e do loader, respeitando `primary`
no CurseForge. Não substitua a versão declarada pela mais recente. Manifestos inválidos ou loaders não suportados
interrompem a instalação. Antes de substituir conteúdo, o Rust confere novamente os requisitos do arquivo baixado
contra a instância. Se forem diferentes, preserve o conteúdo e oriente instalar uma nova cópia.
O arquivo do modpack é consultado para os requisitos e baixado novamente na instalação; não há cache entre essas etapas.
Os testes de requisitos e `bun run verificar:copias-modpacks` cobrem o Forge 47.4.10 em dados controlados,
sem comprovar a execução nativa do Gravitas² 0.9.4.

A instalação de mods compara os identificadores declarados nos metadados dos JARs, sem aliases de compatibilidade.
Versões anteriores do mesmo conjunto de mods, inclusive desativadas, são substituídas após o download completo.
Falhas na publicação restauram os arquivos preservados. Arquivos sem identidade reconhecida só são substituídos
quando o nome coincide. Essa comparação evita duplicação, mas não valida as restrições de versão de todos os mods locais.

## Protótipo de diagnóstico de crashes

`aplicacao/diagnostico_crash.rs` fotografa os logs antes de iniciar o Java e acompanha o código de saída durante
toda a execução. O lançamento redireciona stdout/stderr para `logs/dome-console.log`, recriado a cada partida;
esse arquivo permite investigar falhas anteriores à criação de `latest.log`, sem usar pipes que dependam do launcher.
São lidos apenas logs novos/alterados da sessão: console, latest/debug, até quatro relatórios recentes e `hs_err_pid*`.
Arquivos antigos intactos e trechos anteriores de logs apenas acrescidos são ignorados. A leitura usa os últimos
2 MiB de cada arquivo, com validação de caminhos dentro da instância.

`origem_crash.rs` examina blocos fatais e causas profundas, relacionando entrypoints, mixins, arquivos e classes aos
metadados locais de Fabric, Quilt, Forge/NeoForge e Forge legado. `indice_mods_crash.rs` inspeciona os JARs habilitados
sem executar código, incluindo bibliotecas embutidas até dois níveis, 16 MiB por JAR interno e 64 MiB por mod externo.
Empates permanecem como candidatos; a interface mostra causa provável, confiança e evidências. Memória, Java incompatível
e falhas nativas são categorias separadas, sem atribuição automática a um mod.

`relacoes_crash.rs` conserva os mods nas chamadas contíguas da causa profunda e o dono da classe alvo de um mixin
que falhou, conferindo a classe nos JARs locais. O campo opcional `mods[].relacao` distingue `chamada` e `alvoMixin`
da origem provável. A presença na mesma falha não prova responsabilidade individual nem incompatibilidade formal.
Anotações `pl:mixin:APP` em frames só enumeram transformações aplicadas; não são evidência de falha desses mixins.
O identificador depois de `from mod` termina no primeiro separador, sem absorver nomes da classe alvo.

Saída zero sem relatório fatal novo indica fechamento normal. Um relatório recuperado seguido de `Stopping!` também
respeita a saída zero. A exceção é um relatório novo de erro no carregamento dos mods: o Forge pode mostrar
`Error loading mods` e encerrar com código zero ao fechar essa tela, sem ter conseguido abrir o jogo.
Nesse caso, o relatório com `Description: Mod loading...` e `Failure message:` prevalece sobre `Stopping!`.
Parar pelo launcher registra intenção junto do encerramento do PID e não gera alerta de crash.
Falha ao consultar o processo fica indeterminada; saída anormal sem evidência causal informa
`A origem do crash não foi encontrada.`. Encerramento externo forçado pode ser indistinguível de um crash sem logs.

`obter_diagnostico_crash` consulta o último resultado em memória e `dome:diagnostico-crash` comunica início/encerramento.
A aba Logs exibe o resultado; o aviso global aparece somente em crash. Reiniciar o launcher perde o resultado e não
recupera o código de saída de jogos já abertos. O protótipo não promete identificar todos os crashes nem mede taxa de acerto.
`bun run verificar:crash` exercita a interface com IPC/eventos simulados; os testes Rust usam sessões e JARs sintéticos.
Essas verificações não substituem abrir/fechar e reproduzir crashes reais no Minecraft/WebView2.

Em 19–20/10/2026, foram conferidos na janela nativa Minecraft 26.2/Fabric 0.19.5 e Minecraft 1.20.1/Forge 47.4.23,
com ImmediatelyFast 1.5.4+1.20.4 incompatível e Antique Atlas 8.0.1 sem UnionLib. A rodada detectou e corrigiu o falso
negativo do Forge com saída zero; a repetição real identificou Antique Atlas. Os controles com Quit Game, inclusive
com os relatórios fml antigos presentes, e ENCERRAR pelo launcher não geraram alerta de crash.
O relatório local e os logs ficaram em `testing/crashes-reais/RELATORIO.md` (pasta ignorada pelo Git).
Esses casos cobrem inicialização e menu; não comprovam crashes em mundos/servidores nem execução real de NeoForge/Quilt.

Em 20/10/2026 também foram reproduzidas duas falhas silenciosas de inicialização no Fabric 26.2: Survive 10.2.0-beta
com UnionLib 13.3 (NPE na criação de armadura) e EMF Compat Core 1.1.2 com EMF 3.3.7/ETF 7.2.3 (método alvo de
mixin ausente). Os processos encerraram automaticamente antes do menu, sem tela explicativa do loader.
Os logs e JARs reais foram reanalisados depois da correção das relações. Após uma interrupção por acesso negado
na automação, as duas falhas foram repetidas e conferidas na interface nativa: autor/alvo do mixin e mods da mesma
chamada apareceram separados, com saída -1. EMF/ETF sem EMF Compat e Fabric API sozinho abriram o menu e fecharam
normalmente, mantendo os relatórios antigos. UnionLib sozinho abriu o menu, mas o watchdog interrompeu seu fechamento
com saída -8; o detector ficou inconclusivo, sem atribuir origem apenas pelo thread dump. Consulte
`testing/conflitos-mods/RELATORIO.md` para separar falha de inicialização, falha no encerramento e controles normais.
Para reanalisar um corpus local sem iniciar o jogo, `DOME_CORPUS_CRASH` aponta para um JSON com capturas
(`raiz`, `log`, `principais`, `relacionados`); execute `cargo test --manifest-path src-tauri/Cargo.toml
reanalisa_corpus_local_com_mods_reais -- --ignored --nocapture`. Esse teste é ignorado na CI por depender dos JARs locais.

## Validação e entrega

Para alterações de código, execute:

```powershell
bun run verificar
bun audit
git diff --check
```

`verificar` executa build TypeScript/Vite, `cargo fmt --check`, Clippy com warnings como erro e testes Rust.
Para mudanças exclusivamente documentais, confira conteúdo, caminhos, links e `git diff --check`, sem exigir build.
Adicione testes para comportamento/regressões relevantes, sem testes que apenas espelhem a implementação.
Mudanças em autenticação, Java, instâncias, importação e modpacks também precisam de validação no aplicativo.
Informe exatamente quando conta, serviço ou ambiente impedir um teste; não declare verificações não executadas.

Para skins, modelos ou CSP, execute `bun run verificar:skins`. No Windows, o script requer Edge e Node.js 22.18+
para comunicação do Playwright, mas continua sendo invocado por Bun. Em outros sistemas, instale o navegador
com `bunx playwright install chromium` se necessário. `DOME_CAPTURA_SKINS` aceita um caminho PNG.
O teste verifica os modelos clássico/slim no build de produção e a necessidade de `data:` em `connect-src`
para buffers GLTF lidos por `fetch`. Não substitui conferir o instalador no WebView2.

A aba de skins consulta o perfil uma vez por minuto por conta e compartilha consultas entre montagens da tela.
A última textura carregada fica salva por UUID para preservar a prévia durante falhas, incluindo HTTP 429.
Alterações de skin ou capa forçam nova consulta. A abertura não usa Steve como textura provisória.

Ao concluir, informe mudanças, validação e limitações reais. Forneça título de commit e descrição em português.
Não crie commit, push, tag ou release apenas por terminar uma edição.

## Release

Quando a tarefa incluir publicação, trabalhe por branch/PR, sem commit direto na `main`. Confira repositório
e branch de origem do PR, especialmente em forks. Integre o PR na `main`.

Antes da release: instalação congelada, auditoria, `bun run verificar` e `git diff --check`.
Mantenha versões iguais em `package.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`, atualizando
o lockfile Rust quando necessário.

O commit de release (ex: `release: Dome Launcher v0.3.3`) integrado na `main` dispara a publicação após o sucesso
do workflow `validar-launcher` daquele commit. O push de tag `v*` e o disparo manual também acionam
`release-launcher.yml`. Nesses casos, a CI reaproveita somente a aprovação de um push na `main` com o mesmo SHA
e repositório; sem essa aprovação, executa Clippy e testes nas duas plataformas antes de empacotar.
A validação Windows de um push na `main` guarda `dist` no artefato `frontend-producao`. A release pode
reutilizá lo nas duas plataformas somente quando ele pertence à execução aprovada do mesmo SHA e não expirou.
`src-tauri/tauri.ci.conf.json` desativa o comando de frontend apenas nesse caso. Sem o artefato, o build Tauri
executa normalmente TypeScript e Vite. A interface atual não depende de variáveis de plataforma do Tauri;
se isso mudar, a reutilização entre plataformas deverá ser revista.

O workflow valida a sincronização das 3 versões, cria e envia a tag remota caso ainda não exista e compila
Windows e Linux em paralelo. Os instaladores NSIS, `.deb` e `.AppImage` e suas assinaturas são transferidos
como artefatos para uma etapa única de publicação. `scripts/gerar-manifesto-atualizacao.mjs` exige os três
instaladores assinados e preserva as notas do commit no `latest.json`. Os arquivos `.sig` ficam nos artefatos
internos da CI, e somente os instaladores e o manifesto são publicados como downloads. Uma release nova permanece
como rascunho até todos os uploads terminarem. Chaves de assinatura pertencem aos secrets da CI.

Antes de assinar o AppImage final, o workflow reempacota o SquashFS sem a cópia de `libwayland-client`, para que
o Mesa use a biblioteca da distribuição, e registra a versão em `X-AppImage-Version`. O teste em Xvfb exige
que a janela renderize conteúdo. A compatibilidade de EGL com o driver real deve ser conferida em sessão Wayland.

`.github/actions/preparar-compilacao/action.yml` centraliza Bun, Rust e caches. Pacotes baixados ficam em um
cache separado dos resultados Cargo. Validação preserva somente `target/debug`; release preserva somente
`target/release`, excluindo bundles e arquivos incrementais. Isso reduz transferências e impede que uma
validação sem resultados de release substitua o cache usado para publicar. Sistema operacional, arquitetura,
versão Rust, perfil, manifestos e commit participam das chaves; o Cargo confere novamente os dados restaurados.

O `sccache` 0.18.0 guarda unidades compiladas no serviço de cache do GitHub e publica suas estatísticas nos logs.
Ele complementa o cache de diretórios quando o Cargo precisa recompilar dependências. Erros de comunicação
com o servidor permitem compilar sem esse reaproveitamento. Na CI, compilação incremental e informações
de depuração dos perfis `dev` e `test` ficam desativadas; as asserções e os testes continuam ativos.
Essas opções não alteram o perfil local nem reduzem a otimização do executável de release.

Caches de tags diferentes não são compartilhados pelo GitHub; a branch principal pode alimentar novas tags.
A primeira execução e mudanças de compilador ou dependências ainda podem exigir compilação completa.
Ao atualizar Rust ou sccache, revise versões e chaves na ação local. A release guarda o relatório Cargo no
artefato `tempos-compilacao` de cada plataforma. Compare execuções com estados de cache equivalentes.

No modelo atual, `frontendDist` é incorporado ao executável pelo Tauri. `tauri bundle` pode empacotar um binário
já compilado, mas não atualiza os arquivos da interface incorporados nele. Reutilizar esse executável entre
releases com interfaces diferentes exigiria servir a interface separadamente e rever instalação, CSP,
compatibilidade com os comandos Rust e atualização assinada. O cache de dependências é o reaproveitamento
adotado sem alterar essa arquitetura. Separar o contexto no executável permite reutilizar a biblioteca quando
seus inputs permanecem iguais, mas alterações de versão, configuração ou código Rust ainda podem invalidar
esse resultado. O ganho real deve ser medido em uma execução remota do novo workflow.

O smoke test deve cobrir instalação limpa no Windows sem ferramentas de desenvolvimento, login Microsoft,
Vanilla/Fabric/Forge/NeoForge, seleção/instalação de Java, Modrinth/CurseForge, mundo local, conexão a servidor,
importação/exportação/sync, login Discord, amigos, chat e encerramento de sessão. Valide atualização assinada
com uma versão de teste. No Linux, valide o `.deb`/`.AppImage` em instalação limpa e o lançamento nativo do jogo.
O AppImage usa a marca branca do bundle na raiz e nas variantes de ícone em `hicolor`.
Só declare publicação após o workflow terminar e os assets remotos serem conferidos.
Detecção da atualização, interação para instalar e disponibilidade do pacote são verificações distintas.
No Windows, o NSIS instala para o usuário atual (`bundle.windows.nsis.installMode: currentUser`) e o updater
aplica atualizações silenciosamente (`plugins.updater.windows.installMode: quiet`). O plugin envia `/S` e `/R`
ao instalador: o aplicativo encerra durante a instalação e o NSIS solicita a abertura da versão nova ao concluir.
O reinício após `downloadAndInstall` atende o Linux; no Windows, essa chamada não retorna ao frontend.
Valide download, instalação silenciosa e reabertura com duas versões assinadas antes de confirmar o fluxo real.
A descrição publicada no `latest.json` é guardada antes da instalação e exibida uma única vez, em um modal de
novidades, quando a versão instalada for aberta pela primeira vez. Preserve esse vínculo com `releaseBody`.

As notas versionadas em `.github/releases/vX.Y.Z.md` têm prioridade sobre a mensagem do commit para o corpo da release e do manifesto. Isso preserva as novidades mesmo em merges que alteram a descrição do commit.

## Armazenamento da interface

Use `gravarArmazenamentoLocal` para preferências da interface. O cache de conteúdo instalado fica limitado
a 512 Ki caracteres e não persiste ícones em data URI. A inicialização compacta o cache legado antes de
montar React. Quando falta espaço, a gravação descarta somente esse cache regenerável e tenta novamente.
Uma segunda falha retorna `false`, sem interromper a renderização. Dados de contas, mundos e instâncias
não são removidos. Fluxos de migração que dependem de persistência confirmada devem verificar o resultado.
