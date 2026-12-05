import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { type Instance } from "../hooks/useLauncher";
import { ChevronDown, Copy, ExternalLink, Globe, Play, Plus, Search } from "../iconesPixelados";
import type { ProjetoConteudo } from "./ProjetoDetalheModal";
import { EsqueletoExplore } from "./EsqueletoCarregamento";
import { consultarModpacksDome } from "../services/modpacksDome";

interface ServidorCatalogo {
    project_id: string;
    slug?: string;
    source?: "dome";
    name: string;
    summary: string;
    author: string;
    icon_url?: string | null;
    minecraft_java_server?: {
        address?: string | null;
        content?: {
            kind: string;
            supported_game_versions?: string[];
            recommended_game_version?: string;
            project_id?: string;
            project_name?: string;
            project_icon?: string | null;
            version_id?: string;
        };
        ping?: { data?: { players_online?: number; players_max?: number } | null };
    } | null;
}

interface ResultadoCatalogo {
    hits: ServidorCatalogo[];
    total_hits: number;
}

interface PaginaCatalogo {
    hits: ServidorCatalogo[];
    totalPaginas: number;
}

interface Props {
    abas: ReactNode;
    instancias: Instance[];
    onAbrirProjeto: (projeto: ProjetoConteudo) => void;
    onJogar: (id: string, endereco: string) => Promise<void>;
    onJogarComModpack: (projeto: ProjetoConteudo, endereco: string) => Promise<void>;
}

const LIMITE = 20;
const BOTAO = "inline-flex items-center justify-center gap-1.5 border border-white/10 bg-white/5 px-3 py-2 "
    + "text-xs font-bold text-white/70 hover:bg-white/10 hover:text-white disabled:opacity-40";
const SELETOR = "border border-white/10 bg-[#171717] px-3 py-2 text-xs font-bold text-white/75";

export function ExplorarServidores({ abas, instancias, onAbrirProjeto, onJogar, onJogarComModpack }: Props) {
    const [busca, setBusca] = useState("");
    const [ordenacao, setOrdenacao] = useState("relevance");
    const [tipo, setTipo] = useState("");
    const [fonte, setFonte] = useState("todas");
    const [pagina, setPagina] = useState(0);
    const [tentativa, setTentativa] = useState(0);
    const [resultado, setResultado] = useState<PaginaCatalogo | null>(null);
    const [falhaBusca, setFalhaBusca] = useState(false);
    const [falhaParcial, setFalhaParcial] = useState(false);
    const [acao, setAcao] = useState<{ servidor: ServidorCatalogo; jogar: boolean } | null>(null);
    const [instanciaId, setInstanciaId] = useState("");
    const [ocupado, setOcupado] = useState(false);
    const [servidorPreparando, setServidorPreparando] = useState<string | null>(null);
    const [aviso, setAviso] = useState<{ id: string; texto: string; erro?: boolean } | null>(null);
    const dialogo = useRef<HTMLDialogElement>(null);

    useEffect(() => {
        const controle = new AbortController();
        const timer = setTimeout(async () => {
            const filtros = ["project_types = minecraft_java_server"];
            if (tipo) filtros.push(`minecraft_java_server.content.kind = ${tipo}`);
            const incluirDome = fonte === "dome" || (fonte === "todas" && !tipo);
            const incluirModrinth = fonte !== "dome";
            const limite = incluirDome && incluirModrinth ? LIMITE / 2 : LIMITE;
            const params = new URLSearchParams({
                query: busca.trim(),
                index: ordenacao,
                new_filters: filtros.join(" AND "),
                limit: String(limite),
                offset: String(pagina * limite),
            });
            const consultas: Promise<ResultadoCatalogo>[] = [];
            if (incluirDome) {
                consultas.push(consultarModpacksDome<ResultadoCatalogo>("buscar-servidores", undefined, {
                    busca: busca.trim(), limit: limite, offset: pagina * limite,
                }));
            }
            if (incluirModrinth) {
                consultas.push(fetch(`https://api.modrinth.com/v3/search?${params}`, {
                    signal: controle.signal,
                }).then((resposta) => {
                    if (!resposta.ok) throw new Error(String(resposta.status));
                    return resposta.json() as Promise<ResultadoCatalogo>;
                }));
            }
            const respostas = await Promise.allSettled(consultas);
            if (controle.signal.aborted) return;
            const resultados = respostas.flatMap((resposta) => resposta.status === "fulfilled"
                && Array.isArray(resposta.value?.hits) ? [resposta.value] : []);
            setFalhaBusca(consultas.length > 0 && resultados.length === 0);
            setFalhaParcial(resultados.length > 0 && resultados.length < consultas.length);
            setResultado({
                hits: resultados.flatMap((item) => item.hits),
                totalPaginas: Math.max(0, ...resultados.map((item) => Math.ceil(item.total_hits / limite))),
            });
        }, 250);

        return () => {
            clearTimeout(timer);
            controle.abort();
        };
    }, [busca, ordenacao, tipo, fonte, pagina, tentativa]);

    useEffect(() => {
        const elemento = dialogo.current;
        if (!elemento || !acao) return;
        elemento.showModal();
        return () => elemento.close();
    }, [acao]);

    function limparBusca() {
        setResultado(null);
        setFalhaBusca(false);
        setFalhaParcial(false);
    }

    function abrirAcao(servidor: ServidorCatalogo, jogar: boolean) {
        setAviso(null);
        setInstanciaId("");
        setAcao({ servidor, jogar });
    }

    async function confirmarAcao() {
        const servidor = acao?.servidor;
        const endereco = servidor?.minecraft_java_server?.address;
        if (!acao || !servidor || !endereco || !instanciaId || ocupado) return;
        setOcupado(true);
        try {
            if (acao.jogar) {
                await onJogar(instanciaId, endereco);
            } else {
                await invoke("add_server", { instanceId: instanciaId, name: servidor.name, address: endereco });
                setAviso({ id: servidor.project_id, texto: "Servidor adicionado à instância." });
            }
            setAcao(null);
        } catch (erro) {
            setAviso({ id: servidor.project_id, texto: String(erro), erro: true });
        } finally {
            setOcupado(false);
        }
    }

    async function executarAcaoCartao(servidor: ServidorCatalogo, executar: () => Promise<void>, sucesso?: string) {
        try {
            await executar();
            setAviso(sucesso ? { id: servidor.project_id, texto: sucesso } : null);
        } catch {
            setAviso({ id: servidor.project_id, texto: "Não foi possível concluir a ação.", erro: true });
        }
    }

    async function jogarComModpack(servidor: ServidorCatalogo, projeto: ProjetoConteudo | null, endereco: string) {
        if (servidorPreparando) return;
        if (!projeto) {
            setAviso({ id: servidor.project_id, texto: "O Modrinth não informou o modpack do servidor.", erro: true });
            return;
        }
        setAviso(null);
        setServidorPreparando(servidor.project_id);
        try {
            await onJogarComModpack(projeto, endereco);
        } catch (erro) {
            const texto = erro instanceof Error ? erro.message : String(erro);
            setAviso({ id: servidor.project_id, texto, erro: true });
        } finally {
            setServidorPreparando(null);
        }
    }

    const conteudoSelecionado = acao?.servidor.minecraft_java_server?.content;
    const versoesCompativeis = conteudoSelecionado?.supported_game_versions;
    const destinos = acao?.jogar && versoesCompativeis?.length
        ? instancias.filter((instancia) => versoesCompativeis.includes(instancia.version))
        : instancias;

    return (
        <div className="space-y-6">
            <div className="flex flex-col gap-4">
                <div className="relative">
                    <Search className="absolute left-4 top-1/2 -translate-y-1/2 text-white/20" size={20} />
                    <input
                        type="search"
                        aria-label="Pesquisar servidores"
                        placeholder="Pesquisar servidores..."
                        value={busca}
                        onChange={(evento) => { limparBusca(); setPagina(0); setBusca(evento.target.value); }}
                        className="w-full border border-white/10 bg-white/5 py-4 pl-12 pr-4 outline-none focus:ring-2 focus:ring-emerald-500/40"
                    />
                </div>
                <div className="flex min-w-0 flex-wrap items-center justify-between gap-4">
                    {abas}
                    <div className="flex flex-wrap items-center gap-2">
                        <div className="relative">
                            <select aria-label="Fonte dos servidores" className={`${SELETOR} appearance-none pr-9`} value={fonte}
                                onChange={(evento) => {
                                    limparBusca();
                                    setPagina(0);
                                    setFonte(evento.target.value);
                                    if (evento.target.value === "dome") setTipo("");
                                }}>
                                <option value="todas">Todas as fontes</option>
                                <option value="dome">Dome</option>
                                <option value="modrinth">Modrinth</option>
                            </select>
                            <ChevronDown size={14} className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-white/50" />
                        </div>
                        {fonte !== "dome" && <div className="relative">
                            <select aria-label="Tipo de servidor" className={`${SELETOR} appearance-none pr-9`} value={tipo}
                                onChange={(evento) => { limparBusca(); setPagina(0); setTipo(evento.target.value); }}>
                                <option value="">Todos os tipos</option>
                                <option value="vanilla">Vanilla</option>
                                <option value="modpack">Modpack</option>
                            </select>
                            <ChevronDown size={14} className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-white/50" />
                        </div>}
                        {fonte !== "dome" && <div className="relative">
                            <select aria-label="Ordenar servidores" className={`${SELETOR} appearance-none pr-9`} value={ordenacao}
                                onChange={(evento) => { limparBusca(); setPagina(0); setOrdenacao(evento.target.value); }}>
                                <option value="relevance">Relevância</option>
                                <option value="minecraft_java_server.ping.data.players_online">Jogadores online</option>
                                <option value="minecraft_java_server.verified_plays_2w">Mais jogados</option>
                            </select>
                            <ChevronDown size={14} className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-white/50" />
                        </div>}
                    </div>
                </div>
            </div>

            {falhaBusca ? (
                <div className="flex flex-wrap items-center gap-3 border border-white/10 p-4 text-sm" role="alert">
                    Não foi possível consultar o catálogo de servidores.
                    <button type="button" className={BOTAO}
                        onClick={() => { limparBusca(); setTentativa((valor) => valor + 1); }}>
                        Tentar novamente
                    </button>
                </div>
            ) : !resultado ? <EsqueletoExplore /> : (
                <>
                    {falhaParcial && (
                        <button type="button" className={BOTAO}
                            onClick={() => { limparBusca(); setTentativa((valor) => valor + 1); }}>
                            Uma das fontes está indisponível. Tentar novamente
                        </button>
                    )}
                    {resultado.hits.length === 0 && (
                        <p className="border border-white/10 p-6 text-center text-sm text-white/60">
                            Nenhum servidor encontrado.
                        </p>
                    )}
                    <div className="grid grid-cols-1 gap-6 lg:grid-cols-2 2xl:grid-cols-3">
                        {resultado.hits.map((servidor) => {
                            const dados = servidor.minecraft_java_server;
                            const endereco = dados?.address;
                            const online = dados?.ping?.data?.players_online;
                            const maximo = dados?.ping?.data?.players_max;
                            const modpack = dados?.content?.kind === "modpack" ? dados.content : undefined;
                            const projetoModpack: ProjetoConteudo | null = modpack?.project_id ? {
                                id: modpack.project_id,
                                slug: modpack.project_id,
                                title: modpack.project_name || servidor.name,
                                description: "",
                                icon_url: modpack.project_icon || "",
                                author: "",
                                source: "modrinth",
                                project_type: "modpack",
                                versaoInicialId: modpack.version_id,
                            } : null;
                            return (
                                <article key={`${servidor.source ?? "modrinth"}:${servidor.project_id}`}
                                    className="flex min-w-0 flex-col gap-4 border border-white/5 bg-white/5 p-5 hover:border-white/20">
                                    <div className="flex min-w-0 gap-4">
                                        <div className="grid h-16 w-16 shrink-0 place-items-center overflow-hidden rounded-2xl bg-black/40 text-white/40">
                                            {servidor.icon_url
                                                ? <img src={servidor.icon_url} alt="" loading="lazy" className="h-full w-full object-cover" />
                                                : <Globe size={24} />}
                                        </div>
                                        <div className="min-w-0">
                                            {servidor.source === "dome" ? (
                                                <h3 className="truncate text-lg font-bold">{servidor.name}</h3>
                                            ) : <button type="button" title="Abrir no Modrinth"
                                                className="flex max-w-full items-center gap-2 text-left text-lg font-bold hover:text-emerald-400"
                                                onClick={() => void executarAcaoCartao(servidor, () => openUrl(
                                                    `https://modrinth.com/server/${encodeURIComponent(servidor.slug ?? servidor.project_id)}`
                                                ))}>
                                                <span className="truncate">{servidor.name}</span>
                                                <ExternalLink size={14} className="shrink-0" />
                                            </button>}
                                            {servidor.source === "dome" && <p className="text-xs font-bold text-sky-300">Dome</p>}
                                            {endereco && <p className="truncate text-xs text-white/50">{endereco}</p>}
                                            <p className="mt-1 text-xs text-emerald-300">
                                                {typeof online === "number"
                                                    ? `${online.toLocaleString("pt-BR")}${maximo == null ? "" : ` / ${maximo.toLocaleString("pt-BR")}`} jogadores`
                                                    : <span className="text-white/50">Status indisponível</span>}
                                            </p>
                                        </div>
                                    </div>
                                    <p className="line-clamp-3 text-sm leading-relaxed text-white/60">{servidor.summary}</p>
                                    {projetoModpack && (
                                        <button type="button" className="self-start text-left text-xs font-bold text-emerald-300 hover:underline"
                                            onClick={() => onAbrirProjeto(projetoModpack)}>
                                            Modpack: {projetoModpack.title}
                                        </button>
                                    )}
                                    {endereco && (
                                        <div className="mt-auto flex flex-wrap gap-2 border-t border-white/5 pt-4">
                                            <button type="button" className={BOTAO} onClick={() => void executarAcaoCartao(
                                                servidor, () => navigator.clipboard.writeText(endereco), "Endereço copiado."
                                            )}><Copy size={14} /> Copiar IP</button>
                                            <button type="button" className={BOTAO} onClick={() => abrirAcao(servidor, false)}>
                                                <Plus size={14} /> Adicionar
                                            </button>
                                            <button type="button"
                                                className="inline-flex items-center gap-1.5 bg-emerald-500 px-3 py-2 text-xs font-bold text-black hover:bg-emerald-400 disabled:opacity-50"
                                                disabled={Boolean(modpack && servidorPreparando)}
                                                onClick={() => modpack
                                                    ? void jogarComModpack(servidor, projetoModpack, endereco)
                                                    : abrirAcao(servidor, true)}>
                                                <Play size={14} />
                                                {servidorPreparando === servidor.project_id ? "Preparando..." : "Jogar"}
                                            </button>
                                        </div>
                                    )}
                                    {aviso?.id === servidor.project_id && !acao && (
                                        <p role={aviso.erro ? "alert" : "status"} className="text-xs text-white/75">{aviso.texto}</p>
                                    )}
                                </article>
                            );
                        })}
                    </div>
                    {(pagina > 0 || resultado.totalPaginas > 1) && (
                        <div className="flex flex-wrap items-center justify-center gap-3">
                            <button type="button" className={BOTAO} disabled={pagina === 0}
                                onClick={() => { limparBusca(); setPagina(pagina - 1); }}>
                                Anterior
                            </button>
                            <span className="text-xs text-white/60">Página {pagina + 1}</span>
                            <button type="button" className={BOTAO} disabled={pagina + 1 >= resultado.totalPaginas}
                                onClick={() => { limparBusca(); setPagina(pagina + 1); }}>
                                Próxima
                            </button>
                        </div>
                    )}
                </>
            )}

            <dialog ref={dialogo} aria-labelledby="titulo-acao-servidor"
                className="m-auto w-[min(420px,calc(100%-2rem))] border border-white/10 bg-[#171717] p-5 text-white backdrop:bg-black/65"
                onCancel={(evento) => { evento.preventDefault(); if (!ocupado) setAcao(null); }}>
                {acao && (
                    <form className="space-y-4" onSubmit={(evento) => { evento.preventDefault(); void confirmarAcao(); }}>
                        <h2 id="titulo-acao-servidor" className="font-bold">
                            {acao.jogar ? "Jogar em" : "Adicionar"} {acao.servidor.name}
                        </h2>
                        {destinos.length > 0 ? (
                            <select aria-label="Instância" className={`w-full ${SELETOR}`} value={instanciaId}
                                onChange={(evento) => setInstanciaId(evento.target.value)} disabled={ocupado} required>
                                <option value="" disabled>Selecione uma instância</option>
                                {destinos.map((instancia) => (
                                    <option key={instancia.id} value={instancia.id}>{instancia.name} · {instancia.version}</option>
                                ))}
                            </select>
                        ) : (
                            <p className="text-sm text-white/65">
                                {instancias.length ? "Nenhuma instância tem uma versão compatível." : "Crie uma instância primeiro."}
                                {conteudoSelecionado?.recommended_game_version && ` Versão recomendada: ${conteudoSelecionado.recommended_game_version}.`}
                            </p>
                        )}
                        {aviso?.erro && <p role="alert" className="text-sm text-red-300">{aviso.texto}</p>}
                        <div className="flex justify-end gap-2">
                            <button type="button" className={BOTAO} disabled={ocupado} onClick={() => setAcao(null)}>
                                Cancelar
                            </button>
                            <button type="submit" className={BOTAO} disabled={!instanciaId || ocupado}>
                                {ocupado ? "Aguarde..." : acao.jogar ? "Jogar" : "Adicionar"}
                            </button>
                        </div>
                    </form>
                )}
            </dialog>
        </div>
    );
}
