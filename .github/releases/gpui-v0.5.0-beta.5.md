## Dome Launcher 0.5.0-Beta5

- Ao abrir a biblioteca, o launcher tenta recuperar instâncias sem `instance.json` mesmo quando não há `options.txt` ou `latest.log`. Também reconhece pastas de mundos, logs, dados de modpacks e listas de servidores.
- Se a lista de bibliotecas do loader não informar a versão, o launcher procura esse dado no identificador do perfil Fabric, Forge ou NeoForge.
- Quando a recuperação automática falha, a biblioteca mostra a pasta detectada com um aviso e o botão **Abrir pasta**. Preserve essa pasta. Não é necessário apagar os mundos nem recriar a instância para verificar os arquivos.

Um arquivo totalmente zerado não contém preferências nem tempo jogado recuperáveis. A reconstrução depende dos manifestos locais.

Atualize pelo launcher no Windows x64 ou AppImage Linux x64. Para Debian, instale o novo pacote .deb.
