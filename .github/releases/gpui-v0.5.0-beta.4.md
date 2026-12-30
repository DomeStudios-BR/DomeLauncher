## Dome Launcher 0.5.0-Beta4

Se uma instância sumiu da biblioteca, atualize e abra o launcher com a mesma pasta de instâncias. Não precisa recriar a instância.

- A biblioteca tenta reconstruir o registro danificado usando os manifestos locais do Minecraft e do loader. Se o registro sumiu por completo, também procura sinais de uso do jogo.
- O launcher guarda uma cópia do registro danificado com a extensão `.corrupt`. Mundos e mods permanecem na pasta original. O nome pode voltar ao nome da pasta e preferências ou tempo de jogo podem ser perdidos se o registro estiver ilegível.
- A gravação do registro ao iniciar o jogo e atualizar o tempo jogado passa a usar um arquivo temporário para evitar registros truncados.

- A biblioteca mantém uma cópia das preferências de grupos. Projetos reúne servidores e modpacks, e os pedidos de amizade passam a mostrar o avatar.
- A Beta4 também inclui ajustes de dependências e atualização de modpacks, filtros de servidores e confirmação de acesso ao site pelo Dome ID.

A recuperação depende dos arquivos que ainda estão no disco. Se a instância continuar ausente, preserve a pasta e informe ao suporte quais manifestos estão presentes.

No Windows x64 e no AppImage Linux x64, aceite a atualização no launcher. No Debian, instale o novo pacote `.deb`.
