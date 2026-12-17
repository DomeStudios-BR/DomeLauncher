# Memória do Dome Launcher

O alvo em repouso é ficar abaixo de 50 MB decimais com a janela inicial
visível e sem jogo. No Linux avaliamos o pico de RSS e no Windows o pico do
conjunto de trabalho privado. As métricas têm definições diferentes. Esse valor é uma referência fornecida para
o projeto. Uma medição do Dome sozinha não comprova a diferença em relação a
outros launchers em uma máquina específica.

## Windows

Compile com `cargo build --release --locked`. Abra o executável de release e
deixe a janela visível no Início, sem Minecraft, instalação ou login em andamento.
Para comparar builds, mantenha a mesma biblioteca, escala, tamanho de janela,
conta e estado de cache. No PowerShell, execute na raiz do projeto

```powershell
.\scripts\medir-memoria.ps1
```

O script aguarda 30 segundos e mede apenas o processo da janela. Quando houver
várias janelas, informe `-IdProcesso` com o PID do launcher. Confira o caminho
do executável na saída. A memória privada comprometida inclui páginas que podem
estar fora da RAM. O pico mostrado cobre apenas as amostras coletadas.

### Medição em um runner Windows

O fluxo manual **Medir memória do Dome no Windows** compila a revisão selecionada
em release e cria uma instância Vanilla 1.21.1 no perfil vazio do runner.
O resumo mostra as médias e os picos da memória residente total e privada em MB,
a revisão e o estado do cache. Se a janela não responder ou o cache de notícias
não for criado, a medição é inconclusiva. O limite de 50 MB se aplica ao pico
privado. O driver gráfico do runner pode diferir do computador de uso diário.

## Linux

Para reproduzir a configuração do DEB e do AppImage, execute

```sh
cargo build --release --locked --features oauth-externo
python3 scripts/medir-memoria-linux.py --amostras 90
```

Nessa configuração, mantenha `dome-oauth` ao lado de `dome-launcher`.
O auxiliar carrega GTK e WebKit ao entrar com Microsoft ou Discord. A build
padrão sem essa opção continua usando o próprio executável como auxiliar.

O script cria uma biblioteca temporária com uma instância Vanilla, abre o Dome
e fecha apenas o processo que iniciou. A coleta usa 30 segundos de estabilização
e uma amostra por segundo (30 por padrão, 90 no exemplo). O resultado da meta
fica indeterminado se faltar o cache de notícias ou se aparecer swap na coleta.
Os picos cobrem o período de coleta e excluem a abertura.
A média de CPU usa o tempo de usuário e de sistema durante a coleta, onde
100% corresponde a um núcleo. Coletas menores que um segundo não têm média.
O RSS inclui páginas compartilhadas de bibliotecas e do driver. O PSS divide
essas páginas entre os processos. A memória anônima é apenas parte do total.
Compare cada métrica com ela mesma no mesmo sistema e driver.

No Linux com glibc, o launcher limita o alocador a duas arenas antes de iniciar
o runtime. A configuração explícita do ambiente via `MALLOC_ARENA_MAX` ou
`GLIBC_TUNABLES=glibc.malloc.arena_max=...` tem prioridade. Para comparar
com o limite automático da glibc, use `MALLOC_ARENA_MAX=0` no processo de teste.

No Linux com glibc, 22 segundos após a inicialização, o Dome devolve blocos
livres do alocador e descarta referências a páginas de código e dados
somente leitura do executável, do driver Vulkan, de LLVM, de libstdc++ e de OpenSSL.
O intervalo dá tempo para expirar o pool de imagens (6 segundos). O sistema
pode manter essas páginas no cache de arquivos. A queda de RSS não equivale a
essa mesma quantidade de RAM física liberada. Ao navegar, o processo pode
recarregar páginas e manter um RSS maior ao voltar ao Início.
Após voltar ao Início e aguardar 12 segundos, o Dome pode repetir a limpeza em segundo plano, no máximo uma vez por minuto durante a navegação.
