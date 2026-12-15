import type { PreviaPacoteSocial } from '../social/TransferenciasSociais';
import { SelecaoArquivosPacote } from '../social/SelecaoArquivosPacote';

const PASTAS_CONTEUDO = ['mods', 'resourcepacks', 'shaderpacks'];

/** Mods, resourcepacks e shaderpacks entram sempre no modpack, como referência. */
export function caminhoConteudo(caminho: string): boolean {
    return PASTAS_CONTEUDO.includes(caminho.split('/')[0]);
}

/** Arquivos que podem ser enviados diretamente dentro do pacote. */
export function caminhoPublicavel(caminho: string): boolean {
    return (
        ['config', 'defaultconfigs', 'kubejs', 'scripts'].includes(caminho.split('/')[0]) ||
        ['options.txt', 'optionsof.txt', 'optionsshaders.txt', 'servers.dat'].includes(caminho)
    );
}

export function SelecaoConteudoModpack({
    previa,
    selecionados,
    onAlterar,
    carregando,
}: {
    previa?: PreviaPacoteSocial;
    selecionados: Set<string>;
    onAlterar: (arquivos: Set<string>) => void;
    carregando: boolean;
}) {
    if (carregando)
        return (
            <p role="status" className="modpacks-ajuda">
                Lendo arquivos da instância...
            </p>
        );
    if (!previa) return null;
    const conteudo = previa.arquivos.filter((arquivo) => caminhoConteudo(arquivo.caminho));
    const contar = (pasta: string) => conteudo.filter((arquivo) => arquivo.caminho.startsWith(`${pasta}/`)).length;
    const configuracoes = previa.arquivos.filter((arquivo) => caminhoPublicavel(arquivo.caminho));
    const tamanhoEnviado = configuracoes
        .filter((arquivo) => selecionados.has(arquivo.caminho))
        .reduce((total, arquivo) => total + arquivo.tamanhoBytes, 0);
    return (
        <div>
            <div className="modpacks-incluidos">
                <strong>Já incluídos automaticamente</strong>
                <span>
                    {contar('mods')} mods · {contar('resourcepacks')} resourcepacks · {contar('shaderpacks')} shaders
                </span>
                <p className="modpacks-ajuda">
                    Não precisa selecionar mods, resourcepacks nem shaders: eles sempre entram no modpack. O launcher
                    referencia cada um pelo Modrinth ou pelo CurseForge, e o que não estiver em nenhum dos dois é
                    hospedado pela Dome. Quem instalar baixa tudo automaticamente.
                </p>
            </div>
            <strong className="modpacks-incluidos__titulo">Configurações enviadas no pacote (opcional)</strong>
            {configuracoes.length ? (
                <div className="modpacks-arquivos">
                    <SelecaoArquivosPacote
                        arquivos={configuracoes}
                        selecionados={selecionados}
                        onAlterar={onAlterar}
                        podeSelecionar={caminhoPublicavel}
                    />
                </div>
            ) : (
                <p className="modpacks-ajuda">A instância não tem configurações para enviar.</p>
            )}
            <p className="modpacks-ajuda" aria-live="polite">
                {selecionados.size} arquivos de configuração · {(tamanhoEnviado / 1024 / 1024).toFixed(1)} MiB de até
                64 MiB
            </p>
        </div>
    );
}
