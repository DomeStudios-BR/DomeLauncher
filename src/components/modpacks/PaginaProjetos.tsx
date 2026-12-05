import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { Check, Globe, MoreVertical, Package, Pencil, Plus, Shield, X } from '../../iconesPixelados';
import { EVENTO_SESSAO_SOCIAL_ATUALIZADA } from '../../lib/autenticacaoMicrosoft';
import { obterImagemProjeto } from '../../lib/imagemProjeto';
import { consultarModpacksDome, rotulosProjetoDome, type ListaProjetosDome, type ProjetoDome } from '../../services/modpacksDome';
import { ItemMenuContextual, MenuContextual } from '../context-menu/MenuContextual';
import { PaginaMeusModpacks } from './PublicadorModpacks';

type Aba = 'modpacks' | 'servidores' | 'moderacao';
type Decisao = 'aprovar' | 'rejeitar' | 'retirar';
const botao = 'modpacks-botao';
const destaque = 'modpacks-botao modpacks-botao--destaque';
const larguraMenu = 240;

export default function PaginaProjetos({ conectado, entrar }: { conectado: boolean; entrar: () => void }) {
    const [aba, setAba] = useState<Aba>('modpacks');
    const [lista, setLista] = useState<ListaProjetosDome | null>(null);
    const [recarregar, setRecarregar] = useState(0);
    const [ocupado, setOcupado] = useState(false);
    const [falha, setFalha] = useState('');
    const [erro, setErro] = useState('');
    const [aviso, setAviso] = useState('');
    const [filtro, setFiltro] = useState('');
    const [estado, setEstado] = useState('');
    const [editor, setEditor] = useState<{ id?: string; nome: string; descricao: string; endereco: string } | null>(null);
    const [decisao, setDecisao] = useState<{
        projeto: ProjetoDome; acao: Decisao; comNota: boolean; motivo: string;
    } | null>(null);
    const [menu, setMenu] = useState<{ id: string; x: number; y: number } | null>(null);
    const fecharMenu = useCallback(() => setMenu(null), []);

    useEffect(() => {
        const atualizar = () => {
            setAba('modpacks');
            setLista(null);
            setDecisao(null);
            setMenu(null);
            setEditor(null);
            setRecarregar((valor) => valor + 1);
        };
        window.addEventListener(EVENTO_SESSAO_SOCIAL_ATUALIZADA, atualizar);
        return () => window.removeEventListener(EVENTO_SESSAO_SOCIAL_ATUALIZADA, atualizar);
    }, []);

    useEffect(() => {
        if (!conectado) return;
        let ativo = true;
        setFalha('');
        void consultarModpacksDome<ListaProjetosDome>('projetos')
            .then((projetos) => { if (ativo) setLista(projetos); })
            .catch((e: unknown) => {
                if (ativo) {
                    setLista(null);
                    setFalha(e instanceof Error ? e.message : String(e));
                }
            });
        return () => { ativo = false; };
    }, [aba, conectado, recarregar]);

    async function alterar(executar: () => Promise<unknown>, mensagem: string) {
        if (ocupado) return;
        setOcupado(true);
        setErro('');
        setAviso('');
        try {
            await executar();
            setDecisao(null);
            setEditor(null);
            setAviso(mensagem);
            setRecarregar((valor) => valor + 1);
            window.dispatchEvent(new Event('dome-modpacks-atualizados'));
        } catch (e) {
            setErro(e instanceof Error ? e.message : String(e));
        } finally {
            setOcupado(false);
        }
    }

    function salvarServidor(evento: FormEvent) {
        evento.preventDefault();
        if (!editor) return;
        const { id, ...dados } = editor;
        void alterar(() => consultarModpacksDome(id ? 'editar-servidor' : 'criar-servidor', id, dados), 'Rascunho salvo.');
    }

    const moderando = aba === 'moderacao' && Boolean(lista?.podeModerar);
    const abas: { id: Aba; titulo: string; Icone: typeof Package }[] = [
        { id: 'modpacks', titulo: 'Modpacks', Icone: Package },
        { id: 'servidores', titulo: 'Servidores', Icone: Globe },
    ];
    if (lista?.podeModerar) abas.push({ id: 'moderacao', titulo: 'Moderação', Icone: Shield });
    const itens = (lista?.projetos ?? []).filter((projeto) => {
        if (!moderando && (projeto.tipo !== 'servidor' || projeto.dono !== lista?.perfilId)) return false;
        if (moderando && estado && projeto.estado !== estado) return false;
        return `${projeto.title} ${projeto.author} ${projeto.endereco ?? ''}`.toLowerCase().includes(filtro.toLowerCase().trim());
    });
    const projetoMenu = moderando ? itens.find((projeto) => projeto.id === menu?.id
        && (projeto.estado === 'pendente' || projeto.estado === 'publicado')) : undefined;

    function abrirDecisao(projeto: ProjetoDome, acao: Decisao, comNota = true) {
        fecharMenu();
        setDecisao({ projeto, acao, comNota, motivo: '' });
    }

    return (
        <section aria-label="Projetos" className="space-y-4">
            {!conectado ? (
                <div className="space-y-3 border border-white/10 bg-white/5 p-5">
                    <p className="text-sm text-white/65">Entre na sua conta Dome para gerenciar seus projetos.</p>
                    <button type="button" className={destaque} onClick={entrar}>Entrar</button>
                </div>
            ) : (
                <>
                    <div role="group" aria-label="Seções de projetos"
                        className="flex flex-wrap gap-1 border border-white/10 bg-white/5 p-1">
                        {abas.map(({ id, titulo, Icone }) => (
                            <button
                                type="button" key={id} aria-pressed={aba === id} disabled={ocupado}
                                className={`flex items-center gap-2 px-3 py-2 text-xs font-bold ${aba === id
                                    ? 'bg-emerald-500 text-black' : 'text-white/55 hover:text-white'}`}
                                onClick={() => {
                                    setAba(id);
                                    setEditor(null);
                                    setDecisao(null);
                                    fecharMenu();
                                    setErro('');
                                    setAviso('');
                                    setFiltro('');
                                    setEstado('');
                                }}
                            >
                                <Icone size={14} /> {titulo}
                            </button>
                        ))}
                    </div>
                    {falha && (
                        <div role="alert" className="flex flex-wrap items-center gap-3 border border-white/10 p-3 text-sm">
                            <span>{falha}</span>
                            <button type="button" className={botao} onClick={() => setRecarregar((valor) => valor + 1)}>
                                Tentar novamente
                            </button>
                        </div>
                    )}
                    {aba === 'modpacks' ? <PaginaMeusModpacks /> : lista && (aba === 'servidores' || moderando) && (
                        <div className="space-y-4">
                            {erro && <p role="alert" className="modpacks-erro">{erro}</p>}
                            {aviso && <p role="status" className="modpacks-sucesso">{aviso}</p>}
                            <div className="flex flex-wrap items-center gap-3">
                                <div className="min-w-52 flex-1">
                                    <input className="modpacks-campo" aria-label="Buscar projetos" placeholder="Buscar projetos..."
                                        value={filtro} onChange={(evento) => setFiltro(evento.target.value)} />
                                </div>
                                {moderando ? (
                                    <>
                                        <div className="w-44">
                                            <select className="modpacks-campo" aria-label="Status do projeto" value={estado}
                                                onChange={(evento) => setEstado(evento.target.value)}>
                                                <option value="">Todos os status</option>
                                                {Object.entries(rotulosProjetoDome).map(([id, rotulo]) => (
                                                    <option key={id} value={id}>{rotulo}</option>
                                                ))}
                                            </select>
                                        </div>
                                        <button type="button" className={botao} disabled={ocupado} onClick={() => setRecarregar((valor) => valor + 1)}>
                                            Atualizar
                                        </button>
                                    </>
                                ) : (
                                    <button type="button" className={destaque} disabled={ocupado || !lista.permitido}
                                        onClick={() => setEditor({ nome: '', descricao: '', endereco: '' })}>
                                        <Plus size={14} /> Novo servidor
                                    </button>
                                )}
                            </div>
                            {editor && (
                                <form onSubmit={salvarServidor} className="space-y-3 border border-white/10 bg-white/5 p-4">
                                    <fieldset disabled={ocupado} className="grid gap-3">
                                        <label className="grid gap-1 text-sm">Nome
                                            <input className="modpacks-campo" minLength={3} maxLength={64} required value={editor.nome}
                                                onChange={(evento) => setEditor({ ...editor, nome: evento.target.value })} />
                                        </label>
                                        <label className="grid gap-1 text-sm">Endereço Minecraft Java
                                            <input className="modpacks-campo" maxLength={260} required value={editor.endereco}
                                                placeholder="jogar.exemplo.com"
                                                onChange={(evento) => setEditor({ ...editor, endereco: evento.target.value })} />
                                        </label>
                                        <label className="grid gap-1 text-sm">Descrição
                                            <textarea className="modpacks-campo" minLength={3} maxLength={512} required value={editor.descricao}
                                                onChange={(evento) => setEditor({ ...editor, descricao: evento.target.value })} />
                                        </label>
                                        {editor.id && <p className="text-xs text-white/60">Ao salvar, o servidor volta para rascunho.</p>}
                                        <div className="flex justify-end gap-2">
                                            <button type="button" className={botao} onClick={() => setEditor(null)}>Cancelar</button>
                                            <button type="submit" className={destaque}>Salvar rascunho</button>
                                        </div>
                                    </fieldset>
                                </form>
                            )}
                            {itens.length === 0 && !editor && <p className="modpacks-vazio">Nenhum projeto encontrado.</p>}
                            {itens.map((projeto) => (
                                <article key={projeto.id} className="space-y-3 border border-white/10 bg-white/5 p-4">
                                    <div className="flex items-center gap-3">
                                        {projeto.tipo === 'modpack' ? (
                                            <img alt="" loading="lazy"
                                                src={obterImagemProjeto(projeto.icon_url, 'modpack', projeto.id)}
                                                className="h-12 w-12 shrink-0 rounded-md border border-white/10 object-cover" />
                                        ) : (
                                            <div className="grid h-12 w-12 shrink-0 place-items-center rounded-md border border-white/10 bg-white/5 text-white/55">
                                                <Globe size={20} />
                                            </div>
                                        )}
                                        <div className="min-w-0 flex-1">
                                            <h2 className="break-words font-bold">{projeto.title}</h2>
                                            <p className="text-xs text-white/55">
                                                {projeto.tipo === 'servidor' ? 'Servidor Java' : 'Modpack'} · {projeto.author}
                                            </p>
                                        </div>
                                        <span className={`shrink-0 border px-2 py-1 text-xs font-bold ${projeto.estado === 'publicado'
                                            ? 'border-emerald-500/25 bg-emerald-500/10 text-emerald-300'
                                            : 'border-white/10 text-white/75'}`}>
                                            {rotulosProjetoDome[projeto.estado]}
                                        </span>
                                        {moderando && (projeto.estado === 'pendente' || projeto.estado === 'publicado') && (
                                            <button type="button" className={botao} disabled={ocupado}
                                                aria-label={`Ações de ${projeto.title}`} aria-haspopup="menu"
                                                aria-expanded={projetoMenu?.id === projeto.id}
                                                onClick={(evento) => {
                                                    const { right, bottom } = evento.currentTarget.getBoundingClientRect();
                                                    setMenu({ id: projeto.id, x: right - larguraMenu, y: bottom + 4 });
                                                }}>
                                                <MoreVertical size={16} />
                                            </button>
                                        )}
                                    </div>
                                    {projeto.endereco && <p className="break-all text-sm text-emerald-300">{projeto.endereco}</p>}
                                    <p className="break-words text-sm text-white/75">{projeto.description}</p>
                                    {projeto.motivo && <p className="break-words text-sm text-white/65">Motivo da decisão · {projeto.motivo}</p>}
                                    {moderando && (projeto.body || projeto.versoes.length > 0) && (
                                        <details className="text-sm text-white/65">
                                            <summary className="cursor-pointer font-bold">Detalhes do modpack</summary>
                                            {projeto.body && <p className="mt-2 max-h-64 overflow-auto whitespace-pre-wrap break-all">{projeto.body}</p>}
                                            <ul className="mt-2">
                                                {projeto.versoes.map(({ numero, minecraft, loader }) => (
                                                    <li key={numero}>{numero} · Minecraft {minecraft} · {loader}</li>
                                                ))}
                                            </ul>
                                        </details>
                                    )}
                                    {!moderando && (
                                        <div className="flex flex-wrap gap-2">
                                            <button type="button" className={botao} disabled={ocupado || !lista.permitido}
                                                onClick={() => setEditor({ id: projeto.id, nome: projeto.title,
                                                    descricao: projeto.description, endereco: projeto.endereco ?? '' })}>Editar</button>
                                            {projeto.estado === 'publicado' ? (
                                                <button type="button" className={botao} disabled={ocupado || !lista.permitido}
                                                    onClick={() => void alterar(() => consultarModpacksDome('retirar', projeto.id),
                                                        'Servidor retirado do Explorar.')}>Retirar do Explorar</button>
                                            ) : projeto.estado !== 'pendente' && (
                                                <button type="button" className={destaque} disabled={ocupado || !lista.permitido}
                                                    onClick={() => void alterar(() => consultarModpacksDome('enviar', projeto.id),
                                                        'Servidor enviado para análise.')}>Enviar para análise</button>
                                            )}
                                            <button type="button" className={botao} disabled={ocupado || !lista.permitido}
                                                onClick={() => {
                                                    if (window.confirm(`Excluir o servidor "${projeto.title}"?`)) {
                                                        void alterar(() => consultarModpacksDome('excluir', projeto.id), 'Servidor excluído.');
                                                    }
                                                }}>Excluir</button>
                                        </div>
                                    )}
                                    {decisao?.projeto.id === projeto.id && (
                                        <form className="space-y-3 border-t border-white/10 pt-3" onSubmit={(evento) => {
                                            evento.preventDefault();
                                            const { acao, motivo, projeto: revisado } = decisao;
                                            void alterar(() => consultarModpacksDome('moderar', revisado.id, {
                                                acao, motivo, revisao: revisado.revisao,
                                            }), acao === 'aprovar' ? 'Projeto aprovado e publicado.' :
                                                acao === 'rejeitar' ? 'Projeto rejeitado.' : 'Projeto retirado do Explorar.');
                                        }}>
                                            <fieldset disabled={ocupado} className="space-y-2">
                                                {decisao.comNota ? (
                                                    <label className="grid gap-1 text-sm">Nota para o autor (opcional)
                                                        <input className="modpacks-campo" maxLength={512} value={decisao.motivo}
                                                            onChange={(evento) => setDecisao({ ...decisao, motivo: evento.target.value })} />
                                                    </label>
                                                ) : (
                                                    <p className="text-sm text-white/75">
                                                        Retirar este projeto do Explorar sem deixar uma nota para o autor?
                                                    </p>
                                                )}
                                                <div className="flex gap-2">
                                                    <button type="button" className={botao} onClick={() => setDecisao(null)}>Cancelar</button>
                                                    <button type="submit" className={destaque}>
                                                        {decisao.acao === 'aprovar' ? 'Confirmar aprovação' :
                                                            decisao.acao === 'rejeitar' ? 'Confirmar rejeição' : 'Confirmar retirada'}
                                                    </button>
                                                </div>
                                            </fieldset>
                                        </form>
                                    )}
                                </article>
                            ))}
                            <MenuContextual aberto={Boolean(projetoMenu)} x={menu?.x ?? 0} y={menu?.y ?? 0}
                                largura={larguraMenu} rotulo="Ações de moderação" onFechar={fecharMenu}>
                                {projetoMenu && (projetoMenu.estado === 'pendente' ? (
                                    <>
                                        <ItemMenuContextual icone={<Check size={14} />} destaque
                                            onClick={() => abrirDecisao(projetoMenu, 'aprovar')}>Aprovar</ItemMenuContextual>
                                        <ItemMenuContextual icone={<X size={14} />} perigo
                                            onClick={() => abrirDecisao(projetoMenu, 'rejeitar')}>Rejeitar</ItemMenuContextual>
                                    </>
                                ) : (
                                    <>
                                        <ItemMenuContextual icone={<X size={14} />} perigo
                                            onClick={() => abrirDecisao(projetoMenu, 'retirar', false)}>Retirar do Explorar</ItemMenuContextual>
                                        <ItemMenuContextual icone={<Pencil size={14} />}
                                            onClick={() => abrirDecisao(projetoMenu, 'retirar')}>Retirar com nota</ItemMenuContextual>
                                    </>
                                ))}
                            </MenuContextual>
                        </div>
                    )}
                    {aba !== 'modpacks' && !lista && !falha && <p role="status" className="modpacks-vazio">Carregando projetos...</p>}
                </>
            )}
        </section>
    );
}
