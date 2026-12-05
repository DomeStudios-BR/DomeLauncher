import { gravarArmazenamentoLocal } from "./lib/armazenamentoLocal";
import { obterUrlCabecaMinecraft } from "./lib/avatarMinecraft";
import { Activity, lazy, startTransition, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowLeft,
  AlertCircle,
  ArrowRight,
  Avatar,
  ChevronDown,
  Heart,
  Library,
  Home,
  Loader2,
  LogIn,
  Play,
  MoreVertical,
  Plus,
  Search,
  Settings,
  Users,
  User,
} from "./iconesPixelados";
import { AnimatePresence, motion } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { cn } from "./lib/utils";
import { autenticarComMicrosoft } from "./lib/autenticacaoMicrosoft";
import { OnboardingLauncher } from "./components/OnboardingLauncher";
import CreatingInstancesOverlay from "./components/CreatingInstancesOverlay";
import IndicadorExclusoesInstancias from "./components/IndicadorExclusoesInstancias";
import { ConfirmarTrocaInstanciaModal } from "./components/ConfirmarTrocaInstanciaModal";
import { useLauncher, type Instance } from "./hooks/useLauncher";
import { useBreakpointXl } from "./hooks/useBreakpointXl";
import { useHistoricoNavegacao } from "./hooks/useHistoricoNavegacao";
import type {
  ControleNavegacaoInstancia, EstadoNavegacaoInstancia, RestauracaoNavegacaoInstancia,
} from "./components/InstanceManager";
import type { AbaOrigemProjeto, ProjetoConteudo } from "./components/ProjetoDetalheModal";
import HomePage from "./components/HomePage";
import { LimiteErroSkins } from "./components/LimiteErroSkins";
import { EsqueletoAba } from "./components/EsqueletoCarregamento";
import { NovidadesVersaoModal, type NovidadesVersao } from "./components/NovidadesVersaoModal";
import type { AmigoSocial } from "./components/social/tiposSocial";
import { aplicarCorDestaque, normalizarCorDestaque } from "./lib/corDestaque";
import {
  EVENTO_INSTANCIAS_PUBLICAS_SOCIAIS,
  type PublicacaoInstanciaSocial,
} from "./lib/eventosTransferenciaSocial";
import { solicitarNavegacaoInterna } from "./lib/navegacaoInterna";
import { EVENTO_DIAGNOSTICO_CRASH, type DiagnosticoCrash } from "./lib/diagnosticoCrash";

const carregarSkinManager = () =>
  import("./components/SkinManager").then((modulo) => ({ default: modulo.SkinManager }));
const LoginModal = lazy(() =>
  import("./components/LoginModal").then((modulo) => ({ default: modulo.LoginModal }))
);
const CreateInstanceModal = lazy(() => import("./components/CreateInstanceModal"));
const Explore = lazy(() => import("./components/Explore"));
const Favorites = lazy(() => import("./components/Favorites"));
const LibraryPage = lazy(() => import("./components/LibraryPage"));
const SettingsPage = lazy(() => import("./components/Settings"));
const InstanceManager = lazy(() => import("./components/InstanceManager"));
const SocialSidebar = lazy(() => import("./components/SocialSidebar"));
const RelatarProblemaModal = lazy(() => import("./components/RelatarProblemaModal"));
const PublicadorModpacksGlobal = lazy(() => import("./components/modpacks/PublicadorModpacks")
  .then((modulo) => ({ default: modulo.PublicadorModpacksGlobal })));
const PaginaProjetos = lazy(() => import("./components/modpacks/PaginaProjetos"));
const VisualizacaoInstanciaSocial = lazy(() => import("./components/VisualizacaoInstanciaSocial"));
const carregarProjetoDetalheModal = () => import("./components/ProjetoDetalheModal");
const ProjetoDetalheModal = lazy(carregarProjetoDetalheModal);
const PerfilComunidade = lazy(() => import("./components/PerfilComunidade"));

function TelaSkinsRecuperavel({ user }: { user: MinecraftAccount | null }) {
  const [tentativa, setTentativa] = useState(0);
  const GerenciadorSkins = useMemo(() => lazy(carregarSkinManager), [tentativa]);

  return (
    <LimiteErroSkins
      tentativa={tentativa}
      onTentarNovamente={() => setTentativa((valor) => valor + 1)}
    >
      <Suspense fallback={<EsqueletoAba />}>
        <GerenciadorSkins key={user?.uuid} user={user} />
      </Suspense>
    </LimiteErroSkins>
  );
}

export interface MinecraftAccount {
  uuid: string;
  name: string;
  access_token: string;
  expires_at?: number;
}

interface ModpackInstancia {
  projectId: string;
  versionId: string;
  fileId?: string | null;
  source: "modrinth" | "curseforge" | "dome";
  name: string;
  icon?: string | null;
  modificado?: boolean;
}

type InstalacaoDireta = ProjetoConteudo & {
  finalizarParaServidor?: (erro?: string, instanciaId?: string) => void;
};

async function normalizarImagemAtividade(valor: string | null | undefined): Promise<string | null> {
  const imagem = valor?.trim();
  if (!imagem) return null;

  if (/^https?:\/\//i.test(imagem)) {
    if (imagem.length > 2048) return null;
    try {
      const url = new URL(imagem);
      return url.protocol === "http:" || url.protocol === "https:" ? url.toString() : null;
    } catch {
      return null;
    }
  }

  if (
    imagem.length > 5_000_000 ||
    !/^data:image\/(?:png|jpe?g|webp);base64,/i.test(imagem)
  ) {
    return null;
  }

  return new Promise((resolver) => {
    const elemento = new Image();
    elemento.onload = () => {
      const escala = Math.min(1, 96 / Math.max(elemento.naturalWidth, elemento.naturalHeight));
      const largura = Math.max(1, Math.round(elemento.naturalWidth * escala));
      const altura = Math.max(1, Math.round(elemento.naturalHeight * escala));
      const canvas = document.createElement("canvas");
      canvas.width = largura;
      canvas.height = altura;
      const contexto = canvas.getContext("2d");
      if (!contexto) {
        resolver(null);
        return;
      }

      contexto.imageSmoothingEnabled = true;
      contexto.imageSmoothingQuality = "high";
      contexto.drawImage(elemento, 0, 0, largura, altura);
      const resultado = canvas.toDataURL("image/webp", 0.82);
      resolver(resultado.length <= 180_000 ? resultado : null);
    };
    elemento.onerror = () => resolver(null);
    elemento.src = imagem;
  });
}

function normalizarTextoComparacao(valor: string | null | undefined): string {
  return String(valor ?? "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .trim()
    .toLowerCase();
}

async function encontrarInstanciaDaAtividade(
  instancias: Instance[],
  atividade: AmigoSocial["atividadeAtual"]
): Promise<Instance | null> {
  if (!atividade || atividade.tipo === "launcher") return null;

  if (atividade.tipo === "modpack_exato" && atividade.projectId && atividade.versionId) {
    const resultados = await Promise.all(instancias.map(async (instancia) => {
      try {
        const modpack = await invoke<ModpackInstancia | null>("get_modpack_info", {
          instanceId: instancia.id,
        });
        const corresponde = Boolean(modpack) && !modpack?.modificado && modpack?.source === atividade.source &&
          String(modpack?.projectId) === String(atividade.projectId) &&
          String(modpack?.versionId) === String(atividade.versionId);
        return corresponde ? instancia : null;
      } catch {
        return null;
      }
    }));
    return resultados.find((instancia): instancia is Instance => instancia !== null) ?? null;
  }

  const instanciaPorId = atividade.instanciaId
    ? instancias.find((instancia) => normalizarTextoComparacao(instancia.id) ===
      normalizarTextoComparacao(atividade.instanciaId))
    : null;
  if (instanciaPorId) return instanciaPorId;

  const nomeAtividade = normalizarTextoComparacao(atividade.instanciaNome || atividade.modpackNome);
  if (!nomeAtividade) return null;

  return instancias.find((instancia) => {
    if (normalizarTextoComparacao(instancia.name) !== nomeAtividade) return false;

    const mesmaVersao = !atividade.versaoMinecraft ||
      normalizarTextoComparacao(instancia.version) === normalizarTextoComparacao(atividade.versaoMinecraft);
    const loaderInstancia = instancia.loader_type || instancia.mc_type;
    const mesmoLoader = !atividade.loader ||
      normalizarTextoComparacao(loaderInstancia) === normalizarTextoComparacao(atividade.loader);

    return mesmaVersao && mesmoLoader;
  }) ?? null;
}

const CHAVE_ULTIMA_INSTANCIA = "dome:ultima-instancia-iniciada";
const CHAVE_NOVIDADES_PENDENTES = "dome:novidades-pendentes";
const CHAVE_ULTIMA_NOVIDADE_EXIBIDA = "dome:ultima-novidade-exibida";
const INTERVALO_VERIFICACAO_INSTANCIAS_MS = 2 * 1000;
interface DestinoNavegacao {
  aba: string;
  instanciaId: string;
  estadoInstancia: EstadoNavegacaoInstancia | null;
  projeto: ProjetoConteudo | null;
  origemProjeto: AbaOrigemProjeto;
  atividadeSocial: AmigoSocial | null;
  perfilId: string | null;
}
type TipoExplorePresence = "modpack" | "mod" | "resourcepack" | "shader";
type FonteExplorePresence = "modrinth" | "curseforge" | "dome" | "ambas";
const TITULOS_ABA: Record<string, string> = {
  home: "Início",
  instances: "Biblioteca",
  explore: "Explorar",
  projetos: "Projetos",
  favorites: "Favoritos",
  skins: "Skins",
  profile: "Perfil",
  settings: "Configurações",
  "instance-manager": "Instância",
  "project-detail": "Projeto",
};

export default function App() {
  const { instances, account: contaInicial, loading: carregandoLauncher, launch, launchServer, remove, fetchInstances } = useLauncher();
  const [activeTab, setActiveTab] = useState("home");
  const [perfilVisualizadoId, setPerfilVisualizadoId] = useState<string | null>(null);
  const [selectedInstance, setSelectedInstance] = useState<Instance | null>(null);
  const [trocaPendente, definirTrocaPendente] = useState<{ emExecucao: Instance; iniciar: Instance } | null>(null);
  const cancelarTroca = useCallback(() => definirTrocaPendente(null), []);
  const [isLoginOpen, setIsLoginOpen] = useState(false);
  const [isCreateOpen, setIsCreateOpen] = useState(false);
  const [relatoAberto, setRelatoAberto] = useState(false);
  const [opcoesInstanciaAbertas, definirOpcoesInstanciaAbertas] = useState(false);
  const [execucoesAbertas, definirExecucoesAbertas] = useState(false);
  const barraInstanciaRef = useRef<HTMLElement>(null);
  const [managedInstanceId, setManagedInstanceId] = useState<string>("");
  const [user, setUser] = useState<MinecraftAccount | null>(null);
  const [mapaExecucao, setMapaExecucao] = useState<Record<string, boolean>>({});
  const ultimoMapaExecucao = useRef(mapaExecucao);
  const consultaExecucao = useRef<{ chave: string } | null>(null);
  const [instanciaSendoEncerrada, setInstanciaSendoEncerrada] = useState<string | null>(null);
  const [servidorPorInstancia, setServidorPorInstancia] = useState<Record<string, string>>({});
  const [publicacoesPorInstancia, setPublicacoesPorInstancia] = useState<Record<string, string>>({});
  const [contextoExplore, setContextoExplore] = useState<{
    tipo: TipoExplorePresence;
    fonte: FonteExplorePresence;
    titulo?: string;
  } | null>(null);
  const [ultimaInstanciaIniciada, setUltimaInstanciaIniciada] = useState<string | null>(() =>
    localStorage.getItem(CHAVE_ULTIMA_INSTANCIA)
  );
  const [atualizacaoDisponivel, setAtualizacaoDisponivel] = useState<Update | null>(null);
  const [novidadesVersao, setNovidadesVersao] = useState<NovidadesVersao | null>(null);
  const [instalandoAtualizacao, setInstalandoAtualizacao] = useState(false);
  const [erroAtualizacao, setErroAtualizacao] = useState<string | null>(null);
  const [progressoAtualizacao, setProgressoAtualizacao] = useState<{
    baixados: number;
    total?: number;
  } | null>(null);
  const [projetoDetalhe, setProjetoDetalhe] = useState<ProjetoConteudo | null>(null);
  const [instalacoesDiretas, setInstalacoesDiretas] = useState<InstalacaoDireta[]>([]);
  const modpacksParaServidorEmAndamento = useRef(new Set<string>());
  const [erroInstalacaoDireta, setErroInstalacaoDireta] = useState<string | null>(null);
  const [atividadeSocialDetalhe, setAtividadeSocialDetalhe] = useState<AmigoSocial | null>(null);
  const [abaOrigemProjeto, setAbaOrigemProjeto] = useState<AbaOrigemProjeto>("home");
  const [corDestaque, setCorDestaque] = useState("#10B981");
  const [contasMinecraft, setContasMinecraft] = useState<MinecraftAccount[]>([]);
  const [carregandoContasMinecraft, setCarregandoContasMinecraft] = useState(false);
  const [menuContaAberto, setMenuContaAberto] = useState(false);
  const [socialDrawerAberto, setSocialDrawerAberto] = useState(false);
  const [chatSocialAberto, setChatSocialAberto] = useState(false);
  const [painelSocialRecuado, setPainelSocialRecuado] = useState(true);
  const ehTelaXl = useBreakpointXl();
  const ultimaAssinaturaPresence = useRef<string>("");
  const primeiraAba = useRef(true);
  const menuContaRef = useRef<HTMLDivElement | null>(null);
  const gerenciadorInstanciaRef = useRef<ControleNavegacaoInstancia | null>(null);
  const [navegacaoInstanciaRestaurada, setNavegacaoInstanciaRestaurada] =
    useState<RestauracaoNavegacaoInstancia | null>(null);

  useEffect(() => {
    if (!carregandoLauncher) {
      document.getElementById("inicializacao")?.remove();
    }
  }, [carregandoLauncher]);

  useEffect(() => {
    let ativo = true;
    let cancelar: (() => void) | undefined;

    void listen<DiagnosticoCrash>(
      EVENTO_DIAGNOSTICO_CRASH,
      (evento) => {
        if (evento.payload.estado === "crash") {
          alert(`A instância ${evento.payload.instanceId} encerrou inesperadamente. ${evento.payload.resumo} ` +
            "Consulte as evidências na aba Logs da instância.");
        }
        void fetchInstances();
      }
    ).then((desinscrever) => {
      if (ativo) cancelar = desinscrever;
      else desinscrever();
    }).catch((erro) => console.warn("Falha ao acompanhar o diagnóstico do jogo:", erro));

    return () => {
      ativo = false;
      cancelar?.();
    };
  }, [fetchInstances]);

  const alterarAba = useCallback((aba: string) => {
    if (aba === "profile" && !user) return;
    startTransition(() => setActiveTab(aba));
  }, [user]);

  useEffect(() => {
    if (user || activeTab !== "profile") return;
    setPerfilVisualizadoId(null);
    alterarAba("home");
  }, [activeTab, alterarAba, user]);

  const capturarNavegacao = useCallback((): DestinoNavegacao => ({
    aba: activeTab, instanciaId: managedInstanceId,
    estadoInstancia: gerenciadorInstanciaRef.current?.capturar() ?? null,
    projeto: projetoDetalhe, origemProjeto: abaOrigemProjeto,
    atividadeSocial: atividadeSocialDetalhe, perfilId: perfilVisualizadoId,
  }), [activeTab, managedInstanceId, projetoDetalhe, abaOrigemProjeto, atividadeSocialDetalhe, perfilVisualizadoId]);

  const restaurarNavegacao = useCallback((destino: DestinoNavegacao) => {
    setManagedInstanceId(destino.instanciaId);
    setProjetoDetalhe(destino.projeto);
    setAbaOrigemProjeto(destino.origemProjeto);
    setAtividadeSocialDetalhe(destino.atividadeSocial);
    setPerfilVisualizadoId(destino.perfilId);
    setNavegacaoInstanciaRestaurada(destino.estadoInstancia ? {
      instanciaId: destino.instanciaId, estado: destino.estadoInstancia,
    } : null);
    alterarAba(destino.aba);
  }, [alterarAba]);

  const { historico: historicoNavegacao, registrarSaida, voltar, avancar } =
    useHistoricoNavegacao(capturarNavegacao, restaurarNavegacao);

  const navegarParaAba = useCallback((aba: string, registrarNaMesmaAba = false) => {
    if (aba === "profile" && !user) return;
    if (aba === activeTab && !registrarNaMesmaAba) return;

    registrarSaida();
    alterarAba(aba);
  }, [activeTab, alterarAba, registrarSaida, user]);

  const voltarNavegacao = useCallback(() => {
    if (solicitarNavegacaoInterna(-1)) return;
    voltar();
  }, [voltar]);

  const avancarNavegacao = useCallback(() => {
    if (solicitarNavegacaoInterna(1)) return;
    avancar();
  }, [avancar]);

  useEffect(() => {
    const atualizarPublicacoes = (evento: Event) => {
      const publicacoes = (evento as CustomEvent<PublicacaoInstanciaSocial[]>).detail ?? [];
      setPublicacoesPorInstancia(Object.fromEntries(
        publicacoes.map((publicacao) => [publicacao.instanciaId, publicacao.compartilhamentoId])
      ));
    };
    window.addEventListener(EVENTO_INSTANCIAS_PUBLICAS_SOCIAIS, atualizarPublicacoes);
    return () => window.removeEventListener(EVENTO_INSTANCIAS_PUBLICAS_SOCIAIS, atualizarPublicacoes);
  }, []);

  useEffect(() => {
    const navegarPeloTeclado = (evento: KeyboardEvent) => {
      if (!evento.altKey || evento.ctrlKey || evento.metaKey || evento.shiftKey) return;

      if (evento.key === "ArrowLeft") {
        evento.preventDefault();
        voltarNavegacao();
      }

      if (evento.key === "ArrowRight") {
        evento.preventDefault();
        avancarNavegacao();
      }
    };

    window.addEventListener("keydown", navegarPeloTeclado);
    return () => window.removeEventListener("keydown", navegarPeloTeclado);
  }, [avancarNavegacao, historicoNavegacao, voltarNavegacao]);

  useEffect(() => {
    const navegarPeloMouse = (evento: MouseEvent) => {
      if (evento.button === 3) {
        evento.preventDefault();
        voltarNavegacao();
      }

      if (evento.button === 4) {
        evento.preventDefault();
        avancarNavegacao();
      }
    };

    window.addEventListener("mousedown", navegarPeloMouse, true);
    return () => window.removeEventListener("mousedown", navegarPeloMouse, true);
  }, [avancarNavegacao, historicoNavegacao, voltarNavegacao]);

  useEffect(() => {
    if (primeiraAba.current) {
      primeiraAba.current = false;
      return;
    }
    if (activeTab === "home" || activeTab === "instances") {
      void fetchInstances();
    }
  }, [activeTab, fetchInstances]);

  const carregarContasMinecraft = useCallback(async () => {
    setCarregandoContasMinecraft(true);
    try {
      const contas = await invoke<MinecraftAccount[]>("list_minecraft_accounts");
      setContasMinecraft(contas ?? []);
    } catch (erro) {
      console.error("Falha ao carregar contas salvas", erro);
      setContasMinecraft([]);
    } finally {
      setCarregandoContasMinecraft(false);
    }
  }, []);

  const carregarContaMinecraftAtiva = useCallback(async () => {
    try {
      const account = await invoke<MinecraftAccount | null>("check_auth_status");
      if (!account) {
        setUser(null);
        return;
      }

      const agora = Math.floor(Date.now() / 1000);
      const expiracao = account.expires_at;
      if (expiracao && agora >= expiracao) {
        try {
          const refreshed = await invoke<MinecraftAccount>("refresh_token");
          setUser(refreshed);
          return;
        } catch {
          setUser(account);
          return;
        }
      }

      setUser(account);
    } catch (e) {
      console.error("Falha ao verificar auth", e);
      setUser(null);
    }
  }, []);

  const atualizarSessaoMinecraft = useCallback(async () => {
    await Promise.all([carregarContaMinecraftAtiva(), carregarContasMinecraft()]);
  }, [carregarContaMinecraftAtiva, carregarContasMinecraft]);

  const entrarMicrosoftDireto = useCallback(async () => {
    const conta = await autenticarComMicrosoft();
    setUser(conta);
    await atualizarSessaoMinecraft();
  }, [atualizarSessaoMinecraft]);

  const deslogarContaMinecraft = useCallback(async () => {
    try {
      await invoke("logout");
    } catch (erro) {
      console.error("Falha ao deslogar conta", erro);
    } finally {
      setUser(null);
      await carregarContasMinecraft();
    }
  }, [carregarContasMinecraft]);

  const trocarContaMinecraft = useCallback(
    async (uuid: string) => {
      try {
        const conta = await invoke<MinecraftAccount>("switch_minecraft_account", { uuid });
        setUser(conta);
      } catch (erro) {
        console.error("Falha ao trocar conta", erro);
      } finally {
        await carregarContasMinecraft();
      }
    },
    [carregarContasMinecraft]
  );

  const removerContaMinecraft = useCallback(
    async (uuid: string) => {
      try {
        await invoke("remove_minecraft_account", { uuid });
        if (user?.uuid === uuid) {
          setUser(null);
        }
      } catch (erro) {
        console.error("Falha ao remover conta", erro);
      } finally {
        await atualizarSessaoMinecraft();
      }
    },
    [atualizarSessaoMinecraft, user?.uuid]
  );

  useEffect(() => {
    atualizarSessaoMinecraft();
  }, [atualizarSessaoMinecraft]);

  useEffect(() => {
    const carregarCorDestaque = async () => {
      try {
        const configuracoes = await invoke<{ cor_destaque?: string }>("get_settings");
        setCorDestaque(normalizarCorDestaque(configuracoes?.cor_destaque));
      } catch {
        setCorDestaque("#10B981");
      }
    };

    const aoAtualizarCor = (evento: Event) => {
      const detalhe = (evento as CustomEvent<{ cor?: string }>).detail;
      setCorDestaque(normalizarCorDestaque(detalhe?.cor));
    };

    carregarCorDestaque();
    window.addEventListener("dome:cor-destaque-atualizada", aoAtualizarCor);
    return () => {
      window.removeEventListener("dome:cor-destaque-atualizada", aoAtualizarCor);
    };
  }, []);

  useEffect(() => {
    aplicarCorDestaque(corDestaque);
  }, [corDestaque]);

  useEffect(() => {
    if (!menuContaAberto) {
      return;
    }

    const fecharAoClicarFora = (evento: MouseEvent) => {
      if (
        menuContaRef.current &&
        !menuContaRef.current.contains(evento.target as Node)
      ) {
        setMenuContaAberto(false);
      }
    };

    const fecharAoPressionarEscape = (evento: KeyboardEvent) => {
      if (evento.key === "Escape") {
        setMenuContaAberto(false);
      }
    };

    document.addEventListener("mousedown", fecharAoClicarFora);
    window.addEventListener("keydown", fecharAoPressionarEscape);

    return () => {
      document.removeEventListener("mousedown", fecharAoClicarFora);
      window.removeEventListener("keydown", fecharAoPressionarEscape);
    };
  }, [menuContaAberto]);

  useEffect(() => {
    if (selectedInstance && !instances.some((instancia) => instancia.id === selectedInstance.id)) {
      setSelectedInstance(null);
    }
  }, [instances, selectedInstance]);

  useEffect(() => {
    setMenuContaAberto(false);
    setSocialDrawerAberto(false);
  }, [activeTab]);

  useEffect(() => {
    if (ehTelaXl && socialDrawerAberto) {
      setSocialDrawerAberto(false);
    }
  }, [ehTelaXl, socialDrawerAberto]);

  useEffect(() => {
    if (ultimaInstanciaIniciada) {
      gravarArmazenamentoLocal(CHAVE_ULTIMA_INSTANCIA, ultimaInstanciaIniciada);
    } else {
      localStorage.removeItem(CHAVE_ULTIMA_INSTANCIA);
    }
  }, [ultimaInstanciaIniciada]);

  useEffect(() => {
    const carregarNovidadesPendentes = async () => {
      const valorPendente = localStorage.getItem(CHAVE_NOVIDADES_PENDENTES);
      if (!valorPendente) return;

      try {
        const pendente = JSON.parse(valorPendente) as Partial<NovidadesVersao>;
        if (typeof pendente.versao !== "string" || typeof pendente.conteudo !== "string") {
          localStorage.removeItem(CHAVE_NOVIDADES_PENDENTES);
          return;
        }

        const versaoAtual = (await getVersion()).replace(/^v/i, "");
        const versaoPendente = pendente.versao.replace(/^v/i, "");
        const ultimaExibida = localStorage.getItem(CHAVE_ULTIMA_NOVIDADE_EXIBIDA);
        if (versaoAtual === versaoPendente && ultimaExibida !== versaoAtual) {
          setNovidadesVersao({ versao: versaoAtual, conteudo: pendente.conteudo });
        }
      } catch {
        localStorage.removeItem(CHAVE_NOVIDADES_PENDENTES);
      }
    };

    void carregarNovidadesPendentes();
  }, []);

  const fecharNovidadesVersao = useCallback(() => {
    if (novidadesVersao) {
      gravarArmazenamentoLocal(CHAVE_ULTIMA_NOVIDADE_EXIBIDA, novidadesVersao.versao);
      localStorage.removeItem(CHAVE_NOVIDADES_PENDENTES);
    }
    setNovidadesVersao(null);
  }, [novidadesVersao]);

  const verificarAtualizacoes = useCallback(async () => {
    if (import.meta.env.DEV) {
      return;
    }

    try {
      const atualizacao = await check();
      if (atualizacao) {
        setAtualizacaoDisponivel(atualizacao);
      }
    } catch (erro) {
      console.warn("Falha ao verificar atualização do launcher:", erro);
    }
  }, []);

  const instalarAtualizacao = useCallback(async () => {
    if (!atualizacaoDisponivel || instalandoAtualizacao) {
      return;
    }

    setErroAtualizacao(null);
    setInstalandoAtualizacao(true);
    setProgressoAtualizacao(null);

    const novidadesPendentes: NovidadesVersao = {
      versao: atualizacaoDisponivel.version.replace(/^v/i, ""),
      conteudo: atualizacaoDisponivel.body?.trim() ||
        "Melhorias gerais e correções para deixar sua experiência mais estável.",
    };
    gravarArmazenamentoLocal(CHAVE_NOVIDADES_PENDENTES, JSON.stringify(novidadesPendentes));
    let atualizacaoInstalada = false;

    try {
      await atualizacaoDisponivel.downloadAndInstall((evento) => {
        if (evento.event === "Started") {
          setProgressoAtualizacao({
            baixados: 0,
            total: evento.data.contentLength,
          });
          return;
        }

        if (evento.event === "Progress") {
          setProgressoAtualizacao((anterior) => ({
            baixados: (anterior?.baixados ?? 0) + evento.data.chunkLength,
            total: anterior?.total,
          }));
        }
      });

      atualizacaoInstalada = true;
      await invoke("reiniciar_aplicativo");
    } catch (erro) {
      if (!atualizacaoInstalada) {
        localStorage.removeItem(CHAVE_NOVIDADES_PENDENTES);
      }
      setErroAtualizacao(
        erro instanceof Error
          ? erro.message
          : "Não foi possível instalar a atualização agora."
      );
    } finally {
      setInstalandoAtualizacao(false);
    }
  }, [atualizacaoDisponivel, instalandoAtualizacao]);

  useEffect(() => {
    verificarAtualizacoes();
    const intervalo = window.setInterval(verificarAtualizacoes, 15 * 60 * 1000);
    return () => window.clearInterval(intervalo);
  }, [verificarAtualizacoes]);

  const verificarInstanciasEmExecucao = useCallback(async () => {
    const idsInstancias = instances.map((instancia) => instancia.id);
    const chave = JSON.stringify(idsInstancias);
    if (consultaExecucao.current?.chave === chave) return;
    const consulta = { chave };
    consultaExecucao.current = consulta;

    try {
      const mapa = idsInstancias.length > 0
        ? await invoke<Record<string, boolean>>("get_running_instances", { instanceIds: idsInstancias })
        : {};
      if (consultaExecucao.current !== consulta) return;

      const anterior = ultimoMapaExecucao.current;
      const idsEmExecucao = idsInstancias.filter((id) => mapa?.[id]);
      if (idsEmExecucao.length === Object.keys(anterior).length &&
        idsEmExecucao.every((id) => anterior[id])) return;

      const proximo = Object.fromEntries(idsEmExecucao.map((id) => [id, true]));
      ultimoMapaExecucao.current = proximo;
      setMapaExecucao(proximo);
      if (idsInstancias.some((id) => anterior[id] && !proximo[id])) {
        void fetchInstances();
      }
    } catch (erro) {
      console.warn("Falha ao verificar instâncias em execução", erro);
    } finally {
      if (consultaExecucao.current === consulta) consultaExecucao.current = null;
    }
  }, [instances, fetchInstances]);

  const atualizarPresenceDiscord = useCallback(
    async (payload: {
      detalhes: string;
      estado?: string;
    }) => {
      const assinatura = JSON.stringify(payload);
      if (assinatura === ultimaAssinaturaPresence.current) {
        return;
      }

      try {
        await invoke("atualizar_discord_presence", { payload });
        ultimaAssinaturaPresence.current = assinatura;
      } catch (erro) {
        console.warn("Falha ao atualizar Discord Rich Presence:", erro);
      }
    },
    []
  );

  useEffect(() => {
    verificarInstanciasEmExecucao();
    const intervalo = window.setInterval(() => {
      if (document.visibilityState === "visible") void verificarInstanciasEmExecucao();
    }, INTERVALO_VERIFICACAO_INSTANCIAS_MS);
    const aoVoltarParaJanela = () => {
      verificarInstanciasEmExecucao();
    };
    const aoMudarVisibilidade = () => {
      if (document.visibilityState === "visible") {
        verificarInstanciasEmExecucao();
      }
    };

    window.addEventListener("focus", aoVoltarParaJanela);
    document.addEventListener("visibilitychange", aoMudarVisibilidade);

    return () => {
      window.clearInterval(intervalo);
      window.removeEventListener("focus", aoVoltarParaJanela);
      document.removeEventListener("visibilitychange", aoMudarVisibilidade);
    };
  }, [verificarInstanciasEmExecucao]);

  const instanciaAtiva = useMemo(() => {
    if (instances.length === 0) return null;

    if (
      ultimaInstanciaIniciada &&
      mapaExecucao[ultimaInstanciaIniciada] &&
      instances.some((instancia) => instancia.id === ultimaInstanciaIniciada)
    ) {
      return instances.find((instancia) => instancia.id === ultimaInstanciaIniciada) ?? null;
    }

    if (selectedInstance && mapaExecucao[selectedInstance.id]) {
      return selectedInstance;
    }

    return instances.find((instancia) => mapaExecucao[instancia.id]) ?? null;
  }, [instances, mapaExecucao, selectedInstance, ultimaInstanciaIniciada]);
  const instanciaBarra = activeTab === "instance-manager"
    ? instances.find((instancia) => instancia.id === managedInstanceId) ?? null
    : selectedInstance ?? instanciaAtiva;
  const instanciaBarraEmExecucao = Boolean(instanciaBarra && mapaExecucao[instanciaBarra.id]);
  const instanciasEmExecucao = useMemo(
    () => instances.filter((instancia) => mapaExecucao[instancia.id]),
    [instances, mapaExecucao]
  );
  const outraInstanciaEmExecucao = instanciaAtiva?.id !== instanciaBarra?.id
    ? instanciaAtiva
    : instanciasEmExecucao.find((instancia) => instancia.id !== instanciaBarra?.id) ?? null;
  const mostrarListaExecucoes = instanciasEmExecucao.length > 2 ||
    (instanciasEmExecucao.length === 2 && !instanciaBarraEmExecucao);

  useEffect(() => {
    definirOpcoesInstanciaAbertas(false);
    definirExecucoesAbertas(false);
  }, [activeTab, managedInstanceId]);

  useEffect(() => {
    if (!mostrarListaExecucoes) definirExecucoesAbertas(false);
  }, [mostrarListaExecucoes]);

  useEffect(() => {
    if (!opcoesInstanciaAbertas && !execucoesAbertas) return;
    const fecharMenus = () => {
      definirOpcoesInstanciaAbertas(false);
      definirExecucoesAbertas(false);
    };
    const fecharAoClicarFora = (evento: PointerEvent) => {
      if (evento.target instanceof Node && !barraInstanciaRef.current?.contains(evento.target)) {
        fecharMenus();
      }
    };
    const fecharAoPressionar = (evento: KeyboardEvent) => {
      if (evento.key === "Escape") {
        fecharMenus();
        const seletor = execucoesAbertas ? '[aria-controls="lista-execucoes"]' : '[aria-label="Opções da instância"]';
        barraInstanciaRef.current?.querySelector<HTMLButtonElement>(seletor)?.focus();
      }
    };
    document.addEventListener("pointerdown", fecharAoClicarFora);
    document.addEventListener("keydown", fecharAoPressionar);
    return () => {
      document.removeEventListener("pointerdown", fecharAoClicarFora);
      document.removeEventListener("keydown", fecharAoPressionar);
    };
  }, [opcoesInstanciaAbertas, execucoesAbertas]);

  const instanciaGerenciada = useMemo(
    () => instances.find((instancia) => instancia.id === managedInstanceId) ?? null,
    [instances, managedInstanceId]
  );
  const contasAlternativas = useMemo(() => {
    if (!user) {
      return contasMinecraft;
    }
    return contasMinecraft.filter((conta) => conta.uuid !== user.uuid);
  }, [contasMinecraft, user]);

  const textoProgressoAtualizacao = useMemo(() => {
    if (!progressoAtualizacao) {
      return null;
    }

    const baixarEmMb = (valor: number) => (valor / 1024 / 1024).toFixed(1);
    if (progressoAtualizacao.total && progressoAtualizacao.total > 0) {
      const percentual = Math.min(
        100,
        Math.round((progressoAtualizacao.baixados / progressoAtualizacao.total) * 100)
      );
      return `${percentual}% (${baixarEmMb(progressoAtualizacao.baixados)}MB de ${baixarEmMb(progressoAtualizacao.total)}MB)`;
    }

    return `${baixarEmMb(progressoAtualizacao.baixados)}MB baixados`;
  }, [progressoAtualizacao]);

  const montarPresenceLauncher = useCallback(() => {
    if (activeTab === "settings") {
      return { detalhes: "Nas Configurações", estado: "Ajustando o launcher" };
    }

    if (activeTab === "explore") {
      if (contextoExplore?.titulo) {
        const prefixoTipo =
          contextoExplore.tipo === "modpack"
            ? "modpack"
            : contextoExplore.tipo === "mod"
              ? "mod"
              : contextoExplore.tipo === "resourcepack"
                ? "resource pack"
                : "shader";
        return {
          detalhes: `Vendo ${prefixoTipo} ${contextoExplore.titulo}`,
          estado: contextoExplore.fonte === "ambas"
            ? "Fontes: Modrinth e CurseForge"
            : `Fonte: ${contextoExplore.fonte === "dome" ? "Dome" : contextoExplore.fonte === "curseforge" ? "CurseForge" : "Modrinth"}`,
        };
      }
      return { detalhes: "Explorando conteúdo", estado: "Mods, modpacks e shaders" };
    }

    if (activeTab === "project-detail") {
      if (projetoDetalhe) {
        return {
          detalhes: `Vendo ${projetoDetalhe.title}`,
          estado: `Projeto ${projetoDetalhe.project_type}`,
        };
      }
      return { detalhes: "Vendo projeto", estado: "Analisando detalhes" };
    }

    if (activeTab === "instance-manager") {
      if (instanciaGerenciada) {
        return {
          detalhes: `Gerenciando ${instanciaGerenciada.name}`,
          estado: `${instanciaGerenciada.loader_type || instanciaGerenciada.mc_type} ${instanciaGerenciada.version}`,
        };
      }
      return { detalhes: "Gerenciando instância", estado: "Ajustando arquivos e conteúdo" };
    }

    if (activeTab === "instances") {
      return { detalhes: "Na Biblioteca", estado: `${instances.length} instância(s)` };
    }

    if (activeTab === "favorites") {
      return { detalhes: "Nos Favoritos", estado: "Organizando biblioteca" };
    }

    if (activeTab === "skins") {
      return { detalhes: "No Gerenciador de Skins", estado: "Visualizando..." };
    }

    return { detalhes: "Na tela inicial", estado: "Escolhendo o que jogar" };
  }, [activeTab, contextoExplore, instanciaGerenciada, instances.length, projetoDetalhe]);

  const iniciarInstancia = useCallback(
    async (id: string) => {
      setUltimaInstanciaIniciada(id);
      setServidorPorInstancia((anterior) => {
        const proximo = { ...anterior };
        delete proximo[id];
        return proximo;
      });
      await launch(id);
      const instancia = instances.find((item) => item.id === id);
      await atualizarPresenceDiscord({
        detalhes: instancia ? `Jogando ${instancia.name}` : "Jogando Minecraft",
        estado: instancia
          ? `${instancia.loader_type || instancia.mc_type} ${instancia.version}`
          : "Iniciando sessão",
      });
      setTimeout(() => {
        verificarInstanciasEmExecucao();
      }, 1300);
    },
    [launch, instances, atualizarPresenceDiscord, verificarInstanciasEmExecucao]
  );

  const encerrarInstancia = useCallback(async (id: string): Promise<boolean> => {
    if (instanciaSendoEncerrada) return false;

    setInstanciaSendoEncerrada(id);
    try {
      await invoke("kill_instance", { instanceId: id });
      consultaExecucao.current = null;
      const proximo = { ...ultimoMapaExecucao.current };
      delete proximo[id];
      ultimoMapaExecucao.current = proximo;
      setMapaExecucao(proximo);
      await fetchInstances();
      await verificarInstanciasEmExecucao();
      return true;
    } catch (erro) {
      console.error("Falha ao encerrar a instância:", erro);
      alert(`Não foi possível encerrar o Minecraft: ${erro}`);
      await verificarInstanciasEmExecucao();
      return false;
    } finally {
      setInstanciaSendoEncerrada(null);
    }
  }, [fetchInstances, instanciaSendoEncerrada, verificarInstanciasEmExecucao]);

  const iniciarInstanciaServidor = useCallback(
    async (id: string, address: string) => {
      setUltimaInstanciaIniciada(id);
      setServidorPorInstancia((anterior) => ({ ...anterior, [id]: address }));
      if (!await launchServer(id, address)) return;
      const instancia = instances.find((item) => item.id === id);
      await atualizarPresenceDiscord({
        detalhes: `Jogando no servidor ${address}`,
        estado: instancia
          ? `${instancia.loader_type || instancia.mc_type} ${instancia.version}`
          : "Conectando ao servidor",
      });
      setTimeout(() => {
        verificarInstanciasEmExecucao();
      }, 1300);
    },
    [launchServer, instances, atualizarPresenceDiscord, verificarInstanciasEmExecucao]
  );

  const jogarServidorComModpack = async (projeto: ProjetoConteudo, endereco: string) => {
    if (!user) {
      setIsLoginOpen(true);
      return;
    }
    if (!projeto.versaoInicialId) throw new Error("O Modrinth não informou a versão exigida pelo servidor.");

    const emAndamento = modpacksParaServidorEmAndamento.current;
    if (emAndamento.has(projeto.id)) throw new Error("Este modpack já está sendo preparado para jogar.");
    if (instalacoesDiretas.some((item) => item.id === projeto.id && item.source === projeto.source)) {
      throw new Error("Aguarde a instalação em andamento para jogar neste servidor.");
    }

    emAndamento.add(projeto.id);
    try {
      const instanciasAtuais = await invoke<Instance[]>("get_instances");
      const instalados = await Promise.all(instanciasAtuais.map(async (instancia) => ({
        instancia,
        modpack: await invoke<ModpackInstancia | null>("get_modpack_info", {
          instanceId: instancia.id, somenteMetadados: true,
        })
          .catch(() => null),
      })));
      const compativeis = instalados.filter(({ modpack }) =>
        modpack?.source === "modrinth" && modpack.projectId === projeto.id && modpack.versionId === projeto.versaoInicialId
      );
      const rodando = compativeis.length > 0
        ? await invoke<Record<string, boolean>>("get_running_instances", {
          instanceIds: compativeis.map(({ instancia }) => instancia.id),
        })
        : {};
      const existente = compativeis.find(({ instancia }) => !rodando[instancia.id]);
      if (!existente && compativeis.length > 0) {
        throw new Error("Feche a instância que está em execução antes de entrar neste servidor.");
      }
      const instanciaId = existente?.instancia.id ?? await new Promise<string>((resolve, reject) => {
        setErroInstalacaoDireta(null);
        setInstalacoesDiretas((atuais) => [...atuais, {
          ...projeto,
          finalizarParaServidor: (erro, id) => {
            if (erro || !id) reject(new Error(erro || "A instalação não retornou uma instância para jogar."));
            else resolve(id);
          },
        }]);
      });
      await iniciarInstanciaServidor(instanciaId, endereco);
    } finally {
      emAndamento.delete(projeto.id);
    }
  };
  useEffect(() => {
    if (instanciaAtiva) {
      const enderecoServidor = servidorPorInstancia[instanciaAtiva.id];
      atualizarPresenceDiscord({
        detalhes: enderecoServidor
          ? `Jogando no servidor ${enderecoServidor}`
          : `Jogando ${instanciaAtiva.name}`,
        estado: `${instanciaAtiva.loader_type || instanciaAtiva.mc_type} ${instanciaAtiva.version}`,
      });
      return;
    }

    atualizarPresenceDiscord(montarPresenceLauncher());
  }, [instanciaAtiva, montarPresenceLauncher, servidorPorInstancia, atualizarPresenceDiscord]);

  useEffect(() => {
    let ativo = true;

    const publicarAtividadeSocial = async () => {
      if (!instanciaAtiva) {
        window.dispatchEvent(new CustomEvent("dome:social-atividade-atualizada", {
          detail: {
            emJogo: false,
            atividadeAtual: {
              tipo: "launcher",
              atualizadoEm: new Date().toISOString(),
            },
          },
        }));
        return;
      }

      const servidor = servidorPorInstancia[instanciaAtiva.id] ?? null;
      let modpack: ModpackInstancia | null = null;
      try {
        modpack = await invoke<ModpackInstancia | null>("get_modpack_info", {
          instanceId: instanciaAtiva.id,
        });
      } catch {
        modpack = null;
      }
      if (!ativo) return;

      const iconeUrl = await normalizarImagemAtividade(modpack?.icon || instanciaAtiva.icon);
      if (!ativo) return;
      const compartilhamentoId = publicacoesPorInstancia[instanciaAtiva.id] ?? null;

      const atividadeAtual = modpack?.projectId && modpack?.versionId && !modpack.modificado && !compartilhamentoId
        ? {
            tipo: "modpack_exato",
            instanciaId: instanciaAtiva.id,
            instanciaNome: instanciaAtiva.name,
            servidor,
            source: modpack.source,
            projectId: modpack.projectId,
            versionId: modpack.versionId,
            fileId: modpack.fileId ?? null,
            modpackNome: modpack.name,
            iconeUrl,
            versaoMinecraft: instanciaAtiva.version,
            loader: (instanciaAtiva.loader_type || instanciaAtiva.mc_type || "vanilla").toLowerCase(),
            compartilhamentoId: null,
            publicaAmigos: false,
            atualizadoEm: new Date().toISOString(),
          }
        : {
            tipo: "instancia_personalizada",
            instanciaId: instanciaAtiva.id,
            instanciaNome: instanciaAtiva.name,
            servidor,
            source: null,
            projectId: null,
            versionId: null,
            fileId: null,
            modpackNome: null,
            iconeUrl,
            versaoMinecraft: instanciaAtiva.version,
            loader: (instanciaAtiva.loader_type || instanciaAtiva.mc_type || "vanilla").toLowerCase(),
            compartilhamentoId,
            publicaAmigos: Boolean(compartilhamentoId),
            atualizadoEm: new Date().toISOString(),
          };

      window.dispatchEvent(new CustomEvent("dome:social-atividade-atualizada", {
        detail: {
          emJogo: true,
          atividadeAtual,
        },
      }));
    };

    publicarAtividadeSocial();
    return () => {
      ativo = false;
    };
  }, [instanciaAtiva, publicacoesPorInstancia, servidorPorInstancia]);

  useEffect(() => {
    return () => {
      invoke("encerrar_discord_presence").catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    const temporizador = window.setTimeout(() => {
      void Promise.allSettled([carregarSkinManager(), carregarProjetoDetalheModal()]);
    }, 400);

    return () => window.clearTimeout(temporizador);
  }, []);

  const handleProfileClick = () => {
    setMenuContaAberto(false);
    if (!user) {
      setIsLoginOpen(true);
      return;
    }
    setPerfilVisualizadoId(null);
    navegarParaAba("profile");
  };

  const abrirPerfilSocial = useCallback((perfilId: string) => {
    if (!user) return;
    setPerfilVisualizadoId(perfilId);
    setSocialDrawerAberto(false);
    navegarParaAba("profile");
  }, [navegarParaAba, user]);

  const abrirProjeto = useCallback((origem: AbaOrigemProjeto, projeto: ProjetoConteudo) => {
    setAbaOrigemProjeto(origem);
    setAtividadeSocialDetalhe(null);
    setProjetoDetalhe(projeto);
    navegarParaAba("project-detail", true);
  }, [navegarParaAba]);

  const abrirTrocaVersaoModpack = useCallback((instancia: Instance, projeto: ProjetoConteudo) => {
    setAbaOrigemProjeto("home");
    setAtividadeSocialDetalhe(null);
    setManagedInstanceId(instancia.id);
    setProjetoDetalhe(projeto);
    navegarParaAba("project-detail");
  }, [navegarParaAba]);

  const abrirGerenciadorInstancia = useCallback((instancia: Instance) => {
    setNavegacaoInstanciaRestaurada(null);
    setProjetoDetalhe(null);
    setAtividadeSocialDetalhe(null);
    setManagedInstanceId(instancia.id);
    navegarParaAba("instance-manager", true);
  }, [navegarParaAba]);

  const abrirAtividadeAmigo = useCallback(async (amigo: AmigoSocial) => {
    const atividade = amigo.atividadeAtual;
    if (!atividade || atividade.tipo === "launcher") return;

    setAbaOrigemProjeto("instances");
    const instanciaInstalada = await encontrarInstanciaDaAtividade(instances, atividade);
    if (instanciaInstalada) {
      setProjetoDetalhe(null);
      setAtividadeSocialDetalhe(null);
      setManagedInstanceId(instanciaInstalada.id);
      navegarParaAba("instance-manager");
      return;
    }

    setManagedInstanceId("");

    if (atividade.tipo === "instancia_personalizada") {
      setProjetoDetalhe(null);
      setAtividadeSocialDetalhe(amigo);
      navegarParaAba("instance-manager");
      return;
    }

    if (!atividade.source || !atividade.projectId) return;
    setAtividadeSocialDetalhe(null);
    setProjetoDetalhe({
      id: atividade.projectId,
      title: atividade.modpackNome || atividade.instanciaNome || "Modpack compartilhado",
      description: `${amigo.nome} está jogando este modpack agora.`,
      icon_url: atividade.iconeUrl || "",
      author: amigo.nome,
      slug: atividade.projectId,
      source: atividade.source,
      project_type: "modpack",
      versaoInicialId: atividade.versionId || undefined,
    });
    navegarParaAba("instance-manager");
  }, [instances, navegarParaAba]);

  const menuItems = [
    { id: "home", icon: Home, label: "Início" },
    { id: "explore", icon: Search, label: "Explorar" },
    { id: "favorites", icon: Heart, label: "Favoritos" },
    { id: "skins", icon: Avatar, label: "Skins" },
    { id: "projetos", icon: Library, label: "Projetos" },
  ];
  const ocultarTopbar = false;

  return (
    <div className={cn(
      "app-shell launcher-shell relative flex h-screen w-full overflow-hidden text-white",
      activeTab === "profile" && "perfil-comunidade-ativa"
    )}>
      <aside className="launcher-side-menu relative z-20 flex w-[81px] shrink-0 flex-col">
        <div className="absolute inset-x-0 top-0 flex h-[50px] items-center justify-center gap-1">
          <button
            type="button"
            onClick={voltarNavegacao}
            disabled={historicoNavegacao.anteriores.length === 0 && activeTab !== "instance-manager"}
            aria-label="Voltar"
            title="Voltar (Alt + ←)"
            className={cn(
              "grid h-7 w-7 place-items-center text-white/55 transition-colors",
              "hover:bg-white/[0.05] hover:text-white",
              "disabled:cursor-default disabled:bg-transparent disabled:text-white/15"
            )}
          >
            <ArrowLeft size={15} />
          </button>
          <button
            type="button"
            onClick={avancarNavegacao}
            disabled={historicoNavegacao.proximas.length === 0}
            aria-label="Avançar"
            title="Avançar (Alt + →)"
            className={cn(
              "grid h-7 w-7 place-items-center text-white/55 transition-colors",
              "hover:bg-white/[0.05] hover:text-white",
              "disabled:cursor-default disabled:bg-transparent disabled:text-white/15"
            )}
          >
            <ArrowRight size={15} />
          </button>
        </div>

        <nav className="flex flex-1 flex-col items-center gap-2 px-2 pb-3 pt-[69px]">
          {menuItems.map((item) => (
            <button
              key={item.id}
              onClick={() => navegarParaAba(item.id)}
              className={cn(
                "group relative flex h-11 w-11 items-center justify-center border transition-colors duration-150",
                activeTab === item.id
                  ? "border-emerald-400/45 bg-emerald-500/12 text-emerald-300"
                  : "border-white/10 bg-[#171717] text-white/65 hover:border-white/25 hover:text-white"
              )}
              title={item.label}
            >
              <item.icon size={19} />
              {activeTab === item.id && (
                <motion.div
                  layoutId="indicador-menu-ativo"
                  className="absolute -left-[2px] inset-y-0 w-[3px] bg-emerald-400"
                  transition={{ type: "spring", stiffness: 500, damping: 30 }}
                />
              )}
            </button>
          ))}
        </nav>

        <div className="flex flex-col items-center gap-2 border-t border-white/10 px-2 pb-[12px] pt-[13px]">
          <button type="button" onClick={() => setRelatoAberto(true)}
            aria-label="Reportar problema" title="Reportar problema"
            className="flex h-11 w-11 items-center justify-center border border-white/10 bg-[#171717]
              text-white/65 transition-colors hover:border-white/25 hover:text-white">
            <AlertCircle size={19} />
          </button>
          <button
            onClick={() => navegarParaAba("settings")}
            className={cn(
              "flex h-11 w-11 items-center justify-center border transition-colors duration-150",
              activeTab === "settings"
                ? "border-emerald-400/45 bg-emerald-500/12 text-emerald-300"
                : "border-white/10 bg-[#171717] text-white/65 hover:border-white/25 hover:text-white"
            )}
            title="Configurações"
          >
            <Settings size={19} />
          </button>

          <div ref={menuContaRef} className="relative">
            <button
              type="button"
              onClick={handleProfileClick}
              aria-label={user ? "Abrir perfil da comunidade" : "Entrar com Microsoft"}
              className={cn(
                "flex h-11 w-11 items-center justify-center border transition-colors",
                activeTab === "profile"
                  ? "border-emerald-400/45 bg-emerald-500/12"
                  : "border-white/10 bg-[#171717] hover:border-white/25"
              )}
              title={user ? "Abrir perfil da comunidade" : "Entre com a Microsoft para acessar seu perfil"}
            >
              {user ? (
                <img
                  src={obterUrlCabecaMinecraft(user.uuid) ?? undefined}
                  className="h-7 w-7 object-cover"
                  alt={user.name}
                />
              ) : (
                <div
                  className={cn(
                    "flex items-center justify-center border border-white/10 bg-[#0f0f0f]",
                    "h-7 w-7"
                  )}
                >
                  <User size={18} className="text-white/70" />
                </div>
              )}
            </button>

            <AnimatePresence>
              {menuContaAberto && (
                <motion.div
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: 6 }}
                  className="absolute bottom-0 left-[calc(100%+8px)] z-50 w-72 rounded-2xl border border-white/15 bg-[#101010] p-2"
                >
                  <div className="mb-2 flex items-center justify-between gap-2">
                    <p className="text-[10px] font-black uppercase tracking-wide text-white/70">
                      Contas Minecraft
                    </p>
                    <button
                      onClick={() => {
                        setMenuContaAberto(false);
                        setIsLoginOpen(true);
                      }}
                      className="inline-flex items-center gap-1 border border-white/20 bg-[#1a1a1a] px-1.5 py-1 text-[10px] font-bold uppercase tracking-wide text-white/80 hover:text-white"
                    >
                      <Plus size={10} />
                      Adicionar
                    </button>
                  </div>

                  {user ? (
                    <div className="mb-2 border border-emerald-400/30 bg-emerald-500/10 p-2">
                      <div className="flex items-center gap-2">
                        <img
                          src={obterUrlCabecaMinecraft(user.uuid) ?? undefined}
                          alt={user.name}
                          className="h-8 w-8"
                        />
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-xs font-bold text-white">{user.name}</p>
                          <p className="text-[10px] text-emerald-300">Conta ativa</p>
                        </div>
                        <button
                          onClick={async () => {
                            await deslogarContaMinecraft();
                            setMenuContaAberto(false);
                          }}
                          className="border border-white/20 bg-[#1a1a1a] px-1.5 py-1 text-[10px] font-bold uppercase tracking-wide text-white/80 hover:text-white"
                        >
                          Sair
                        </button>
                      </div>
                    </div>
                  ) : (
                    <button
                      onClick={() => {
                        setMenuContaAberto(false);
                        setIsLoginOpen(true);
                      }}
                      className="mb-2 flex w-full items-center justify-center gap-2 border border-white/20 bg-[#1a1a1a] px-2 py-2 text-xs font-black uppercase tracking-wide text-white hover:border-white/40"
                    >
                      <LogIn size={12} />
                      Entrar com Microsoft
                    </button>
                  )}

                  {carregandoContasMinecraft ? (
                    <div className="flex items-center justify-center gap-2 py-2 text-xs text-white/60">
                      <Loader2 size={12} className="animate-spin" />
                      Carregando contas...
                    </div>
                  ) : contasAlternativas.length === 0 ? (
                    <p className="py-2 text-xs text-white/45">
                      {user ? "Nenhuma outra conta salva." : "Nenhuma conta salva."}
                    </p>
                  ) : (
                    <div className="max-h-56 space-y-2 overflow-y-auto scrollbar-hide">
                      {contasAlternativas.map((conta) => {
                        return (
                          <div key={conta.uuid} className="border border-white/10 bg-[#161616] p-2">
                            <div className="flex items-center gap-2">
                              <img
                                src={obterUrlCabecaMinecraft(conta.uuid) ?? undefined}
                                alt={conta.name}
                                className="h-7 w-7"
                              />
                              <div className="min-w-0 flex-1">
                                <p className="truncate text-xs font-bold text-white/90">{conta.name}</p>
                                <p className="text-[10px] text-white/45">Disponível</p>
                              </div>
                              <button
                                onClick={async () => {
                                  await trocarContaMinecraft(conta.uuid);
                                  setMenuContaAberto(false);
                                }}
                                className="border border-white/20 bg-[#1c1c1c] px-1.5 py-1 text-[10px] font-bold uppercase tracking-wide text-white/80 hover:text-white"
                              >
                                Usar
                              </button>
                              <button
                                onClick={async () => {
                                  const confirmar = confirm(
                                    `Remover a conta "${conta.name}" do launcher?`
                                  );
                                  if (!confirmar) return;
                                  await removerContaMinecraft(conta.uuid);
                                }}
                                className="border border-red-400/35 bg-red-500/10 px-1.5 py-1 text-[10px] font-bold uppercase tracking-wide text-red-200 hover:text-red-100"
                              >
                                Remover
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </div>
      </aside>

      <div className="launcher-corpo flex min-w-0 flex-1 overflow-hidden">
        <main className="launcher-principal relative z-10 flex min-w-0 flex-1 flex-col overflow-hidden">
        <AnimatePresence>
          {atualizacaoDisponivel && (
            <motion.div
              initial={{ y: -16, opacity: 0 }}
              animate={{ y: 0, opacity: 1 }}
              exit={{ y: -16, opacity: 0 }}
              className="absolute left-6 right-6 top-4 z-40"
            >
              <div className="mx-auto max-w-3xl border border-emerald-300/40 bg-[#101010] p-4">
                <p className="text-xs font-black uppercase tracking-wide text-emerald-300">
                  Atualização disponível
                </p>
                <p className="mt-1 text-sm text-white">
                  A versão <span className="font-bold">{atualizacaoDisponivel.version}</span> do launcher já está pronta.
                </p>

                {erroAtualizacao && (
                  <p className="mt-2 text-xs text-red-300">{erroAtualizacao}</p>
                )}

                {instalandoAtualizacao && (
                  <p className="mt-2 text-xs text-white/70">
                    Baixando atualização... {textoProgressoAtualizacao ?? ""}
                  </p>
                )}

                <div className="mt-3 flex gap-2">
                  <button
                    onClick={() => {
                      setAtualizacaoDisponivel(null);
                      setErroAtualizacao(null);
                      setProgressoAtualizacao(null);
                    }}
                    className="border border-white/20 bg-[#171717] px-3 py-1.5 text-xs font-bold uppercase tracking-wide text-white/80 hover:text-white"
                  >
                    Depois
                  </button>
                  <button
                    onClick={instalarAtualizacao}
                    disabled={instalandoAtualizacao}
                    className={cn(
                      "border px-3 py-1.5 text-xs font-bold uppercase tracking-wide transition-colors",
                      instalandoAtualizacao
                        ? "cursor-not-allowed border-white/20 bg-[#171717] text-white/40"
                        : "border-emerald-400 bg-emerald-500 text-[#07120a] hover:bg-emerald-400"
                    )}
                  >
                    {instalandoAtualizacao ? "Atualizando..." : "Atualizar e reiniciar"}
                  </button>
                </div>
              </div>
            </motion.div>
          )}
        </AnimatePresence>

        {!ocultarTopbar && (
          <header className="launcher-topbar glass-topbar flex h-[68px] items-center justify-between px-6">
            <div className="flex items-center gap-4">
              <h2 className="font-['MinecraftTen','Sora',sans-serif] text-[20px] tracking-[0.4px] text-white">
                {TITULOS_ABA[activeTab] ?? ""}
              </h2>
              {activeTab === "skins" && (
                <span className="border border-emerald-400/25 bg-emerald-400/[0.08] px-2 py-0.5 text-[9px] font-black uppercase tracking-[0.16em] text-emerald-300">
                  Beta
                </span>
              )}

            </div>

            <div className="flex items-center gap-2">
              {!ehTelaXl && activeTab !== "instance-manager" && (
                <button
                  onClick={() => setSocialDrawerAberto(true)}
                  className="inline-flex items-center gap-1 border border-white/20 bg-[#171717] px-2 py-1 text-[11px] font-bold uppercase tracking-wide text-white/80 hover:text-white"
                >
                  <Users size={12} />
                  Social
                </button>
              )}
            </div>
          </header>
        )}

        <div
          className={cn(
            "min-h-0 flex-1 scrollbar-hide",
            activeTab === "settings" ? "overflow-y-hidden" : "overflow-y-auto",
            !ocultarTopbar && "launcher-painel-conteudo",
            activeTab === "instance-manager" ? "launcher-painel-instancia pb-28"
              : activeTab === "settings" ? "px-6 py-6"
                : activeTab === "profile" ? "" : "px-6 pb-24 pt-6"
          )}
        >
          <Suspense fallback={<EsqueletoAba />}>
            <AnimatePresence mode="popLayout">
            <Activity key="home" mode={activeTab === "home" ? "visible" : "hidden"}>
              <motion.div
                key="home"
                initial={false}
                animate={{ opacity: 1, y: 0 }}
                className="h-full"
              >
                <HomePage
                  user={user}
                  instances={instances}
                  instanciaAtivaId={instanciaAtiva?.id ?? null}
                  onSelectInstance={(instance) => {
                    setSelectedInstance(instance);
                    abrirGerenciadorInstancia(instance);
                  }}
                  onLaunch={(id) => {
                    if (!user) {
                      setIsLoginOpen(true);
                      return;
                    }
                    iniciarInstancia(id);
                  }}
                  onLaunchServer={(id, address) => {
                    if (!user) {
                      setIsLoginOpen(true);
                      return;
                    }
                    iniciarInstanciaServidor(id, address);
                  }}
                  onLogin={() => setIsLoginOpen(true)}
                  biblioteca={(
                    <Suspense fallback={<EsqueletoAba />}>
                      <LibraryPage
                        instances={instances}
                        instanciaAtivaId={instanciaAtiva?.id ?? null}
                        onSelectInstance={(instance) => {
                          setSelectedInstance(instance);
                        }}
                        onDesselecionarInstancia={() => {
                          setSelectedInstance(null);
                        }}
                        onAbrirGerenciadorInstancia={abrirGerenciadorInstancia}
                        onLaunch={(id) => iniciarInstancia(id)}
                        onDelete={(id) => remove(id)}
                        onCreateNew={() => setIsCreateOpen(true)}
                        onAtualizarInstancias={fetchInstances}
                        onTrocarVersaoModpack={abrirTrocaVersaoModpack}
                        publicacoesSociais={publicacoesPorInstancia}
                        user={user}
                        onLogin={() => setIsLoginOpen(true)}
                      />
                    </Suspense>
                  )}
                />
              </motion.div>
            </Activity>

            {activeTab === "instances" && (
              <motion.div
                key="instances"
                initial={{ opacity: 0, y: 10 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -10 }}
              >
                <LibraryPage
                  instances={instances}
                  instanciaAtivaId={instanciaAtiva?.id ?? null}
                  onSelectInstance={(instance) => {
                    setSelectedInstance(instance);
                  }}
                  onDesselecionarInstancia={() => {
                    setSelectedInstance(null);
                  }}
                  onAbrirGerenciadorInstancia={(instance) => {
                    abrirGerenciadorInstancia(instance);
                  }}
                  onLaunch={(id) => iniciarInstancia(id)}
                  onDelete={(id) => remove(id)}
                  onCreateNew={() => setIsCreateOpen(true)}
                  onAtualizarInstancias={fetchInstances}
                  onTrocarVersaoModpack={abrirTrocaVersaoModpack}
                  publicacoesSociais={publicacoesPorInstancia}
                  user={user}
                  onLogin={() => setIsLoginOpen(true)}
                />
              </motion.div>
            )}

            {activeTab === "profile" && (
              <motion.div
                key="profile"
                initial={{ opacity: 0, y: 10 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -10 }}
                className="min-h-full"
              >
                <PerfilComunidade
                  key={perfilVisualizadoId ?? "me"}
                  instances={instances}
                  minecraftUuid={user?.uuid}
                  perfilId={perfilVisualizadoId}
                  onAbrirInstancia={abrirGerenciadorInstancia}
                  onAbrirBiblioteca={() => navegarParaAba("instances")}
                  onGerenciarContas={() => setMenuContaAberto(true)}
                  onAbrirPerfil={abrirPerfilSocial}
                />
              </motion.div>
            )}

            <Activity key="explore" mode={activeTab === "explore" ? "visible" : "hidden"}>
              <motion.div
                key="explore"
                initial={false}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: -10 }}
              >
                <Explore
                  instancias={instances}
                  instalacoesEmAndamento={instalacoesDiretas.map((item) => `${item.source}:${item.id}`)}
                  onJogarServidor={iniciarInstanciaServidor}
                  onJogarServidorComModpack={jogarServidorComModpack}
                  onAtualizarPresencaExplore={setContextoExplore}
                  onAbrirProjeto={(projeto, instalarAgora) => {
                    if (instalarAgora) {
                      if (!user && projeto.project_type === "modpack") { setIsLoginOpen(true); return; }
                      if (projeto.source === "modrinth" && modpacksParaServidorEmAndamento.current.has(projeto.id)) return;
                      setErroInstalacaoDireta(null);
                      setInstalacoesDiretas((atuais) => atuais.some((item) =>
                        item.id === projeto.id && item.source === projeto.source)
                        ? atuais : [...atuais, projeto]);
                      return;
                    }
                    abrirProjeto("explore", projeto);
                  }}
                />
              </motion.div>
            </Activity>

            {activeTab === "projetos" && (
              <motion.div key="projetos" initial={{ opacity: 0 }} animate={{ opacity: 1 }} className="h-full">
                <Suspense fallback={<EsqueletoAba />}>
                  <PaginaProjetos conectado={Boolean(user)} entrar={() => setIsLoginOpen(true)} />
                </Suspense>
              </motion.div>
            )}

            {activeTab === "favorites" && (
              <motion.div
                key="favorites"
                initial={{ opacity: 0, x: 10 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: -10 }}
              >
                <Favorites
                  instancias={instances}
                  instalacoesEmAndamento={instalacoesDiretas.map((item) => `${item.source}:${item.id}`)}
                  onAbrirProjeto={(projeto, instalarAgora) => {
                    if (!instalarAgora) { abrirProjeto("favorites", projeto); return; }
                    if (!user && projeto.project_type === "modpack") { setIsLoginOpen(true); return; }
                    if (projeto.source === "modrinth" && modpacksParaServidorEmAndamento.current.has(projeto.id)) return;
                    setErroInstalacaoDireta(null);
                    setInstalacoesDiretas((atuais) => atuais.some((item) =>
                      item.id === projeto.id && item.source === projeto.source)
                      ? atuais : [...atuais, projeto]);
                  }}
                />
              </motion.div>
            )}

            {activeTab === "project-detail" && projetoDetalhe && (
              <motion.div
                key={`project-detail-${projetoDetalhe.id}`}
                initial={{ opacity: 0, x: 10 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: -10 }}
              >
                <ProjetoDetalheModal
                  projeto={projetoDetalhe}
                  instancias={instances}
                  instanciaInicialId={
                    abaOrigemProjeto === "home" ||
                    abaOrigemProjeto === "instance-manager" ||
                    abaOrigemProjeto === "instances"
                      ? managedInstanceId
                      : undefined
                  }
                  usuarioLogado={Boolean(user)}
                  onSolicitarLogin={() => setIsLoginOpen(true)}
                  onInstanciaCriada={() => void fetchInstances()}
                  rotuloAcao={
                    abaOrigemProjeto === "home" || abaOrigemProjeto === "instances"
                      ? "Baixar"
                      : "Instalar"
                  }
                  onVoltar={() => {
                    const anterior = historicoNavegacao.anteriores[historicoNavegacao.anteriores.length - 1];
                    if (anterior?.aba === abaOrigemProjeto) voltarNavegacao();
                    else navegarParaAba(abaOrigemProjeto);
                  }}
                />
              </motion.div>
            )}

            {activeTab === "settings" && (
              <motion.div
                key="settings"
                className="h-full"
                initial={{ opacity: 0, scale: 0.98 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.98 }}
              >
                <SettingsPage />
              </motion.div>
            )}

            {activeTab === "skins" && (
              <motion.div
                key="skins"
                initial={{ opacity: 0, scale: 0.98 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.98 }}
              >
                <TelaSkinsRecuperavel user={user} />
              </motion.div>
            )}

            {activeTab === "instance-manager" && projetoDetalhe && abaOrigemProjeto === "instances" && (
              <motion.div
                key={`instance-manager-social-${projetoDetalhe.id}`}
                initial={{ opacity: 0, scale: 0.98 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.98 }}
                className="h-full overflow-y-auto px-6 py-6 scrollbar-hide"
              >
                <ProjetoDetalheModal
                  projeto={projetoDetalhe}
                  instancias={instances}
                  usuarioLogado={Boolean(user)}
                  onSolicitarLogin={() => setIsLoginOpen(true)}
                  onInstanciaCriada={() => void fetchInstances()}
                  rotuloAcao="Baixar"
                  onVoltar={() => {
                    setProjetoDetalhe(null);
                    navegarParaAba("home");
                  }}
                />
              </motion.div>
            )}

            {activeTab === "instance-manager" && atividadeSocialDetalhe && (
              <motion.div
                key={`instance-manager-custom-social-${atividadeSocialDetalhe.friendProfileId}`}
                initial={{ opacity: 0, scale: 0.98 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.98 }}
                className="h-full"
              >
                <VisualizacaoInstanciaSocial
                  amigo={atividadeSocialDetalhe}
                  onAbrirBiblioteca={() => {
                    setAtividadeSocialDetalhe(null);
                    void fetchInstances();
                    navegarParaAba("home");
                  }}
                />
              </motion.div>
            )}

            {(activeTab === "instance-manager" ||
              (activeTab === "project-detail" && abaOrigemProjeto === "instance-manager")) &&
              managedInstanceId &&
              !atividadeSocialDetalhe &&
              !(projetoDetalhe && abaOrigemProjeto === "instances") && (
              <motion.div
                key="instance-manager"
                initial={{ opacity: 0, scale: 0.98 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.98 }}
                className={cn(
                  "h-full bg-[#0d0d0e]",
                  activeTab === "project-detail" && "hidden"
                )}
              >
                <InstanceManager
                  key={managedInstanceId}
                  ref={gerenciadorInstanciaRef}
                  instanceId={managedInstanceId}
                  navegacaoAtiva={activeTab === "instance-manager"}
                  navegacaoRestaurada={navegacaoInstanciaRestaurada}
                  onRegistrarNavegacao={registrarSaida}
                  onBack={() => navegarParaAba("home")}
                  onAbrirProjeto={(projeto) => abrirProjeto("instance-manager", projeto)}
                  onInstanceUpdate={(novoId) => {
                    if (novoId) setManagedInstanceId(novoId);
                    void fetchInstances();
                  }}
                />
              </motion.div>
            )}
            </AnimatePresence>
          </Suspense>
        </div>

        <AnimatePresence>
          {instanciaBarra &&
            activeTab !== "projetos" &&
            activeTab !== "project-detail" && (
            <motion.footer ref={barraInstanciaRef}
              initial={{ y: 80, opacity: 0 }}
              animate={{ y: 0, opacity: 1 }}
              exit={{ y: 80, opacity: 0 }}
              className={cn(
                "absolute bottom-0 left-0 right-0 p-6 transition-[padding]",
                "pointer-events-none",
                ehTelaXl && chatSocialAberto && "pr-[384px]"
              )}
            >
              <div className="mx-auto max-w-[1600px]">
                <div className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-4
                  border border-white/15 bg-[#101010] p-3">
                  <div className="flex min-w-0 items-center gap-3">
                    <div className="h-11 w-11 shrink-0 overflow-hidden border border-white/10">
                      <img src={instanciaBarra.icon} alt="" className="h-full w-full object-cover" />
                    </div>
                    <div className="min-w-0">
                      <p className="truncate text-sm font-bold">{instanciaBarra.name}</p>
                      <p className="truncate text-xs text-white/50">
                        {instanciaBarra.loader_type || instanciaBarra.mc_type} {instanciaBarra.version}
                      </p>
                      {mostrarListaExecucoes ? (
                        <div className="pointer-events-auto relative mt-0.5 text-[11px]">
                          <button type="button"
                            aria-expanded={execucoesAbertas}
                            aria-controls="lista-execucoes"
                            onClick={() => {
                              definirOpcoesInstanciaAbertas(false);
                              definirExecucoesAbertas(!execucoesAbertas);
                            }}
                            className="flex max-w-full items-center gap-1.5 text-emerald-300 hover:underline">
                            <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-400" />
                            <span className="truncate">{instanciasEmExecucao.length} instâncias em execução</span>
                            <ChevronDown size={12} className={cn("shrink-0", execucoesAbertas && "rotate-180")} />
                          </button>
                          {execucoesAbertas && (
                            <ul id="lista-execucoes" aria-label="Instâncias em execução"
                              className="absolute bottom-full left-0 z-50 mb-3 max-h-[40vh] w-64 overflow-y-auto
                                border border-white/15 bg-[#181818] p-2 text-sm shadow-xl">
                              {instanciasEmExecucao.map((instancia) => (
                                <li key={instancia.id}
                                  className="flex min-w-0 items-center justify-between gap-3 px-2 py-1.5 hover:bg-white/5">
                                  <span title={instancia.name} className="truncate text-xs font-bold">{instancia.name}</span>
                                  <button type="button" disabled={Boolean(instanciaSendoEncerrada)}
                                    aria-label={`Encerrar ${instancia.name}`}
                                    onClick={() => void encerrarInstancia(instancia.id)}
                                    className="shrink-0 text-xs text-red-300/80 underline hover:text-red-300 disabled:opacity-50">
                                    {instanciaSendoEncerrada === instancia.id ? "Encerrando…" : "Encerrar"}
                                  </button>
                                </li>
                              ))}
                            </ul>
                          )}
                        </div>
                      ) : outraInstanciaEmExecucao && (
                        <p className="pointer-events-auto mt-0.5 flex min-w-0 items-center gap-1.5 text-[11px]">
                          <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-400" />
                          <button type="button" onClick={() => setSelectedInstance(outraInstanciaEmExecucao)}
                            className="truncate text-emerald-300 hover:underline">
                            {outraInstanciaEmExecucao.name} em execução
                          </button>
                          <span className="text-white/30">·</span>
                          <button type="button" disabled={Boolean(instanciaSendoEncerrada)}
                            onClick={() => void encerrarInstancia(outraInstanciaEmExecucao.id)}
                            className="shrink-0 text-red-300/80 underline hover:text-red-300 disabled:opacity-50">
                            {instanciaSendoEncerrada === outraInstanciaEmExecucao.id ? "encerrando" : "encerrar"}
                          </button>
                        </p>
                      )}
                    </div>
                  </div>
                  <button type="button"
                    style={{ fontFamily: "MinecraftTen, Sora, sans-serif", fontSize: 20 }}
                    onClick={() => {
                      if (instanciaBarraEmExecucao) {
                        void encerrarInstancia(instanciaBarra.id);
                        return;
                      }
                      if (!user) {
                        setIsLoginOpen(true);
                        return;
                      }
                      if (outraInstanciaEmExecucao) {
                        definirTrocaPendente({ emExecucao: outraInstanciaEmExecucao, iniciar: instanciaBarra });
                        return;
                      }
                      iniciarInstancia(instanciaBarra.id);
                    }}
                    disabled={instanciaSendoEncerrada === instanciaBarra.id}
                    title={instanciaBarraEmExecucao ? "Encerrar o Minecraft" : undefined}
                    className={cn(
                      "group pointer-events-auto flex min-h-12 min-w-36 items-center justify-center gap-3 border px-6 py-2",
                      "text-xl tracking-wide transition-colors",
                      "shadow-[inset_0_-4px_0_#0003,inset_0_2px_0_#fff2] disabled:cursor-wait disabled:opacity-60",
                      instanciaBarraEmExecucao
                        ? "cursor-pointer border-emerald-400/25 bg-emerald-400/10 text-emerald-300 hover:border-red-400/40 hover:bg-red-400/10 hover:text-red-300"
                        : user
                        ? "border-emerald-400 bg-emerald-500 text-[#07120a] hover:bg-emerald-400"
                        : "border-white/15 bg-[#1b1b1b] text-white hover:bg-[#252525]"
                    )}
                  >
                    {instanciaSendoEncerrada === instanciaBarra.id ? (
                      <Loader2 size={16} className="animate-spin" />
                    ) : instanciaBarraEmExecucao ? (
                      <span className="h-2 w-2 bg-emerald-400" />
                    ) : !user ? (
                      <LogIn size={18} />
                    ) : (
                      <Play
                        fill="currentColor"
                        size={18}
                        className="transition-transform group-hover:translate-x-0.5"
                      />
                    )}
                    <span>
                      {instanciaSendoEncerrada === instanciaBarra.id
                        ? "ENCERRANDO"
                        : instanciaBarraEmExecucao
                          ? "ENCERRAR"
                          : !user
                            ? "LOGIN"
                            : "JOGAR"}
                    </span>
                  </button>
                  <div className="pointer-events-auto relative justify-self-end">
                    <button type="button" aria-label="Opções da instância"
                      aria-expanded={opcoesInstanciaAbertas}
                      onClick={() => {
                        definirExecucoesAbertas(false);
                        definirOpcoesInstanciaAbertas(!opcoesInstanciaAbertas);
                      }}
                      className="flex h-10 w-10 items-center justify-center border border-transparent
                        text-white/60 hover:border-white/20 hover:text-white">
                      <MoreVertical size={20} />
                    </button>
                    {opcoesInstanciaAbertas && (
                      <div className="absolute bottom-full right-0 z-50 mb-3 w-56 border border-white/15
                        bg-[#181818] p-2 text-sm shadow-xl" onClick={() => definirOpcoesInstanciaAbertas(false)}>
                        {activeTab === "instance-manager" ? (
                          <button type="button" onClick={() => gerenciadorInstanciaRef.current?.editar()}
                            className="w-full px-3 py-2 text-left hover:bg-white/5">Editar instância</button>
                        ) : (
                          <button type="button" onClick={() => abrirGerenciadorInstancia(instanciaBarra)}
                            className="w-full px-3 py-2 text-left hover:bg-white/5">Gerenciar instância</button>
                        )}
                        <button type="button" onClick={() => {
                          void invoke("abrir_pasta_instancia", { instanceId: instanciaBarra.id })
                            .catch(() => setErroInstalacaoDireta("N\u00e3o foi poss\u00edvel abrir a pasta da instância."));
                        }} className="w-full px-3 py-2 text-left hover:bg-white/5">Abrir pasta</button>
                        {activeTab === "instance-manager" && (
                          <button type="button" onClick={() => gerenciadorInstanciaRef.current?.excluir()}
                            className="w-full px-3 py-2 text-left text-red-400 hover:bg-red-400/10">
                            Excluir instância
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </motion.footer>
          )}
        </AnimatePresence>
        <AnimatePresence>
          {trocaPendente && (
            <ConfirmarTrocaInstanciaModal
              nomeEmExecucao={trocaPendente.emExecucao.name}
              nomeParaIniciar={trocaPendente.iniciar.name}
              onCancelar={cancelarTroca}
              onIniciarJunto={() => {
                definirTrocaPendente(null);
                iniciarInstancia(trocaPendente.iniciar.id);
              }}
              onEncerrarEIniciar={() => {
                definirTrocaPendente(null);
                void encerrarInstancia(trocaPendente.emExecucao.id)
                  .then((encerrada) => {
                    if (encerrada) void iniciarInstancia(trocaPendente.iniciar.id);
                  });
              }}
            />
          )}
        </AnimatePresence>
        <IndicadorExclusoesInstancias />
        <CreatingInstancesOverlay gavetaSocialAberta={!ehTelaXl && socialDrawerAberto} />
      </main>

        <div
          className={cn(
            ehTelaXl
              ? cn(
                  "relative flex shrink-0 transition-[width] duration-200",
                  painelSocialRecuado ? "w-[72px]" : "w-[340px]"
                )
              : cn(
                  "fixed inset-0 z-[80] transition-colors duration-200",
                  socialDrawerAberto
                    ? "visible bg-black/70"
                    : "invisible pointer-events-none bg-black/0"
                )
          )}
          onClick={() => {
            if (!ehTelaXl) setSocialDrawerAberto(false);
          }}
        >
          <div
            className={cn(
              ehTelaXl
                ? "flex h-full w-full"
                : cn(
                    "absolute right-0 top-0 h-full transition-transform duration-200",
                    socialDrawerAberto ? "translate-x-0" : "translate-x-full"
                  )
            )}
            onClick={(evento) => evento.stopPropagation()}
          >
            {!carregandoLauncher && (
              <Suspense fallback={
                <div className="h-full w-full border-l border-white/10 bg-[#101010] p-4">
                  <div className="h-9 w-9 animate-pulse bg-white/[0.06]" />
                </div>
              }>
                <SocialSidebar
                  usuarioMinecraft={user}
                  onEntrarMicrosoft={entrarMicrosoftDireto}
                  iconeAtividadeLocal={instanciaAtiva?.icon}
                  className={cn(
                    "h-full min-h-0 shrink-0",
                    ehTelaXl && "w-full",
                    !ehTelaXl && "w-[340px]",
                    !ehTelaXl && "max-w-[92vw]"
                  )}
                  onFecharDrawer={ehTelaXl ? undefined : () => setSocialDrawerAberto(false)}
                  onAlterarChatAberto={setChatSocialAberto}
                  onAbrirAtividadeAmigo={abrirAtividadeAmigo}
                  onAbrirPerfil={abrirPerfilSocial}
                  recuado={ehTelaXl && painelSocialRecuado}
                  onAlternarRecuo={
                    ehTelaXl ? () => setPainelSocialRecuado((anterior) => !anterior) : undefined
                  }
                />
              </Suspense>
            )}
          </div>
        </div>
      </div>

      <Suspense fallback={null}><PublicadorModpacksGlobal /></Suspense>

      {isLoginOpen && (
        <Suspense fallback={null}>
          <LoginModal
            isOpen={isLoginOpen}
            onClose={() => setIsLoginOpen(false)}
            onLoginConcluido={(conta) => {
              setUser(conta);
              atualizarSessaoMinecraft();
            }}
          />
        </Suspense>
      )}
      <OnboardingLauncher
        usuario={user}
        carregando={carregandoLauncher}
        temDadosExistentes={Boolean(contaInicial) || instances.length > 0}
        onEntrar={entrarMicrosoftDireto}
        onCriarInstancia={() => setIsCreateOpen(true)}
        onImportar={() => navegarParaAba("instances")}
      />
      {isCreateOpen && (
        <Suspense fallback={null}>
          <CreateInstanceModal
            isOpen={isCreateOpen}
            onClose={() => setIsCreateOpen(false)}
            onCreated={() => void fetchInstances()}
          />
        </Suspense>
      )}
      <Suspense fallback={null}>
        {instalacoesDiretas.map((projeto) => (
          <ProjetoDetalheModal
            key={`instalacao-${projeto.source}-${projeto.id}`}
            projeto={projeto}
            instancias={instances}
            usuarioLogado={Boolean(user)}
            instalarAoAbrir
            somenteInstalacao
            exigirVersaoInicial={Boolean(projeto.finalizarParaServidor)}
            onInstanciaCriada={() => void fetchInstances()}
            onVoltar={() => undefined}
            onFinalizarInstalacaoDireta={(erro, instanciaId) => {
              if (projeto.finalizarParaServidor) projeto.finalizarParaServidor(erro, instanciaId);
              else if (erro) setErroInstalacaoDireta(`${projeto.title}: ${erro}`);
              setInstalacoesDiretas((atuais) => atuais.filter((item) =>
                item.id !== projeto.id || item.source !== projeto.source));
            }}
          />
        ))}
      </Suspense>
      {erroInstalacaoDireta && (
        <div role="alert" className="fixed bottom-6 right-6 z-[100] max-w-md rounded-xl bg-red-950 p-4 text-sm">
          <p>{erroInstalacaoDireta}</p>
          <button className="mt-2 text-xs underline" onClick={() => setErroInstalacaoDireta(null)}>Fechar</button>
        </div>
      )}
      <NovidadesVersaoModal novidades={novidadesVersao} onClose={fecharNovidadesVersao} />
      {relatoAberto && <Suspense fallback={null}>
        <RelatarProblemaModal onFechar={() => setRelatoAberto(false)} />
      </Suspense>}
      </div>
  );
}
