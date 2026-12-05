import assert from "node:assert/strict";
import { createServer } from "vite";
import { chromium } from "playwright";

const servidor = await createServer({ server: { port: 0, open: false, warmup: { clientFiles: [] } } });
let navegador;
let pagina;
try {
    await servidor.listen();
    navegador = await chromium.launch({ channel: "msedge", headless: true, timeout: 15000 });
    pagina = await navegador.newPage({ viewport: { width: 1350, height: 850 } });
    pagina.setDefaultTimeout(30000);
    const erros = [];
    pagina.on("pageerror", (erro) => {
        erros.push(erro.message);
        console.error("Erro na interface durante a verificação:", erro.message);
    });
    await pagina.addInitScript(() => {
        const teste = window.verificacaoInicio = {
            dados: {
                get_minecraft_news: [{ titulo: "Notícia Minecraft", descricao: "Descrição", url: "https://example.org/1",
                    imagem_url: "/dome-launcher.ico", publicado_em: "2026-10-18T12:00:00Z" }],
                get_launcher_news: [{ id: "dome-1", titulo: "Notícia Dome", resumo: "Descrição", conteudo: "Artigo",
                    imagemUrl: "", categoria: "noticia", versao: "", publicadoEm: "2026-10-19T12:00:00Z" }],
                get_instances: [{ id: "teste", name: "Instância teste", version: "1.21.11", mc_type: "Vanilla",
                    path: "instancias/teste", last_played: "2026-10-18T12:00:00Z" }],
                get_servers: [{ name: "Servidor teste", address: "teste.local", port: 25565 }],
                get_worlds: [{ name: "Mundo teste", path: "saves/teste" }],
                ping_server: { motd: "Servidor online", playerCount: "3/20", ping: 42 },
            },
            consultas: [], bloqueados: [], pendentes: [],
            falhas: location.search.includes("falhaInicial") ? ["get_minecraft_news", "get_launcher_news"] : [],
            liberar() {
                this.bloqueados = [];
                this.pendentes.splice(0).forEach((resolver) => resolver());
            },
        };
        let callbackAtual = 0;
        window.__TAURI_INTERNALS__ = {
            metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
            transformCallback: () => ++callbackAtual,
            unregisterCallback: () => {},
            invoke: async (comando, argumentos = {}) => {
                teste.consultas.push(comando);
                if (comando === "kill_instance") {
                    delete teste.dados.get_running_instances[argumentos.instanceId];
                    return null;
                }
                const dados = structuredClone(teste.dados[comando]);
                const falhar = teste.falhas.includes(comando);
                if (teste.bloqueados.includes(comando)) {
                    await new Promise((resolver) => teste.pendentes.push(resolver));
                }
                if (falhar) throw new Error("Falha simulada");
                if (dados !== undefined) return dados;
                if (comando === "get_modpack_info") {
                    if (argumentos.instanceId !== "teste" || argumentos.somenteMetadados !== true) {
                        throw new Error("A Biblioteca deve consultar somente os metadados da instância selecionada.");
                    }
                    return { projectId: "pack-teste", versionId: "v1", name: "Pack teste", source: "modrinth" };
                }
                if (comando === "get_minecraft_versions") return { versions: [{ id: "1.21.1", type: "release" }] };
                if (comando === "listar_categorias_busca_online") return [];
                if (comando === "gerenciar_modpacks_dome") return [];
                if (comando === "search_mods_online") return argumentos.platform === "modrinth" ? [{
                    id: "pesquisa-pack", title: "Pacote pesquisado", slug: "pesquisa-pack", author: "Dome",
                    description: "Resultado de teste", platform: "modrinth", project_type: "modpack",
                }] : [];
                if (comando === "plugin:event|listen") return ++callbackAtual;
                if (comando === "plugin:app|version") return "0.4.4";
                if (comando === "get_running_instances" || comando === "get_settings") return {};
                if (comando === "list_minecraft_accounts") return [];
                if (comando === "gerenciar_transferencias_sociais") return { pedidos: [] };
                return null;
            },
        };
        window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
    });
    await pagina.goto(servidor.resolvedUrls.local[0], { waitUntil: "domcontentloaded" });
    const inicio = pagina.locator(".home-dome-figma");
    const novidades = inicio.locator("section").filter({ has: pagina.getByText("Novidades", { exact: true }) });
    const recentes = inicio.locator("section").filter({ has: pagina.getByText("Volte a jogar", { exact: true }) });
    await novidades.getByText("Notícia Minecraft", { exact: true }).waitFor();
    await recentes.getByText("3/20 jogadores", { exact: true }).waitFor();
    await pagina.getByRole("button", { name: "Entrar com Microsoft", exact: true }).click();
    const iniciarLogin = pagina.getByRole("button", { name: "INICIAR LOGIN", exact: true });
    await iniciarLogin.waitFor();
    assert(await iniciarLogin.isEnabled());
    await pagina.getByRole("button", { name: "Fechar login" }).click();
    await iniciarLogin.waitFor({ state: "hidden" });

    await pagina.evaluate(async () => {
        const { addCreatingInstance } = await import('/src/stores/creatingInstances.ts');
        addCreatingInstance({ id: 'instalacao-teste', name: 'Instalação de teste', version: '1.21.1',
            type: 'Vanilla', status: 'installing', progress: 100, message: 'Instalando na biblioteca...',
            icon: '/dome-launcher.ico' });
    });
    const indicador = pagina.getByText('Instalação de teste', { exact: true });
    const painelSocial = pagina.locator('.launcher-social');
    await indicador.waitFor();
    const conferirMargemDoPainel = (larguraPainel) => pagina.waitForFunction((larguraPainel) => {
        const aviso = [...document.querySelectorAll('p')].find(elemento => elemento.textContent === 'Instalação de teste');
        const cartao = aviso?.parentElement?.parentElement?.parentElement;
        const painel = document.querySelector('.launcher-social');
        if (!cartao || !painel) return false;
        const margem = parseFloat(getComputedStyle(document.documentElement).fontSize) * 2;
        const esquerdaPainel = painel.getBoundingClientRect().left;
        return Math.abs(esquerdaPainel - (innerWidth - larguraPainel)) < 1
            && Math.abs(esquerdaPainel - cartao.getBoundingClientRect().right - margem) < 1;
    }, larguraPainel);
    await conferirMargemDoPainel(72);
    await pagina.getByRole('button', { name: 'Abrir painel social', exact: true }).click();
    await conferirMargemDoPainel(340);
    await pagina.getByRole('button', { name: 'Recolher painel social', exact: true }).click();
    await conferirMargemDoPainel(72);
    await pagina.setViewportSize({ width: 960, height: 640 });
    await pagina.getByRole('button', { name: 'Social', exact: true }).click();
    await painelSocial.waitFor();
    await conferirMargemDoPainel(340);
    await pagina.setViewportSize({ width: 1350, height: 850 });
    await pagina.evaluate(async () => {
        const { removeCreatingInstance } = await import('/src/stores/creatingInstances.ts');
        removeCreatingInstance('instalacao-teste');
    });
    await indicador.waitFor({ state: 'hidden' });
    console.log('Indicador de instalação mantém a margem com o painel social recolhido, aberto e em modo gaveta.');
    await pagina.waitForFunction(() => window.verificacaoInicio.consultas.includes("concluir_migracoes_iniciais"));
    const cartaoBiblioteca = inicio.locator('[data-instancia-id="teste"]');
    await cartaoBiblioteca.waitFor();
    const consultasModpack = () => pagina.evaluate(() => window.verificacaoInicio.consultas
        .filter((comando) => comando === "get_modpack_info").length);
    assert.equal(await consultasModpack(), 0, "Abrir o Início não deve consultar os modpacks da Biblioteca.");
    await cartaoBiblioteca.click({ button: "right" });
    await pagina.getByRole("menuitem", { name: "Trocar versão do modpack", exact: true }).waitFor();
    assert.equal(await consultasModpack(), 1);
    await pagina.keyboard.press("Escape");
    await pagina.getByRole("menu", { name: "Menu contextual" }).waitFor({ state: "hidden" });

    const consultasExecucao = await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        const contar = () => teste.consultas.filter((comando) => comando === "get_running_instances").length;
        teste.bloqueados = ["get_running_instances"];
        const antes = contar();
        window.dispatchEvent(new Event("focus"));
        document.dispatchEvent(new Event("visibilitychange"));
        const novas = contar() - antes;
        teste.liberar();
        return novas;
    });
    assert.equal(consultasExecucao, 1, "Foco e visibilidade devem compartilhar a consulta em andamento.");

    await pagina.waitForTimeout(300);
    await pagina.evaluate(() => {
        window.cartaoNoticia = document.querySelector(".home-dome-figma section button");
        window.cartaoServidor = document.querySelector(".home-dome-figma article");
    });
    const ocultar = async () => {
        await pagina.getByRole("button", { name: "Favoritos", exact: true }).click();
        await inicio.waitFor({ state: "hidden" });
    };
    const abrir = () => pagina.getByRole("button", { name: "Início", exact: true }).click();
    const comandosAtualizacao = ["get_minecraft_news", "get_launcher_news", "get_servers", "get_worlds", "ping_server"];
    const bloquear = () => pagina.evaluate((comandos) => {
        window.verificacaoInicio.bloqueados = comandos;
    }, comandosAtualizacao);
    const conferirPreservacao = async () => {
        assert(await pagina.evaluate(() => window.cartaoNoticia.isConnected && window.cartaoServidor.isConnected),
            "Trocar de aba deve preservar os cartões no DOM.");
        assert.equal(await novidades.locator(".animate-spin").count(), 0,
            "A atualização deve manter as novidades visíveis sem spinner.");
        await recentes.getByText("3/20 jogadores", { exact: true }).waitFor();
    };

    await ocultar();
    const consultasAntes = await pagina.evaluate((comandos) => window.verificacaoInicio.consultas
        .filter((comando) => comandos.includes(comando)).length, comandosAtualizacao);
    await pagina.evaluate(() => {
        window.dispatchEvent(new Event("focus"));
        document.dispatchEvent(new Event("visibilitychange"));
    });
    await pagina.clock.install();
    await pagina.clock.fastForward(31_000);
    assert.equal(await pagina.evaluate((comandos) => window.verificacaoInicio.consultas
        .filter((comando) => comandos.includes(comando)).length, comandosAtualizacao), consultasAntes,
    "A aba oculta deve pausar suas consultas e o ping periódico.");
    await pagina.clock.resume();
    await bloquear();
    await pagina.evaluate(() => {
        window.amostrasInicio = [];
        let quadros = 0;
        const amostrar = () => {
            const inicio = document.querySelector(".home-dome-figma");
            if (inicio.checkVisibility()) {
                const secoes = [...inicio.querySelectorAll("section")].filter((secao) =>
                    ["Novidades", "Volte a jogar"].includes(secao.querySelector("h2")?.textContent));
                const elementos = [inicio.parentElement, ...secoes,
                    ...secoes.flatMap((secao) => [...secao.querySelectorAll("article, button.group")])];
                window.amostrasInicio.push(Math.min(...elementos.map((elemento) =>
                    Number(getComputedStyle(elemento).opacity))));
            }
            if (++quadros < 60) requestAnimationFrame(amostrar);
        };
        requestAnimationFrame(amostrar);
    });
    await abrir();
    await pagina.waitForFunction(() => window.verificacaoInicio.pendentes.length >= 4);
    await conferirPreservacao();
    assert(await pagina.evaluate(() => window.amostrasInicio.length > 0
        && window.amostrasInicio.every((opacidade) => opacidade >= 0.99)),
    "Os cartões preservados não devem repetir a animação de entrada ao voltar.");
    await pagina.evaluate(() => window.verificacaoInicio.liberar());
    await pagina.waitForTimeout(300);
    await conferirPreservacao();
    assert(await pagina.evaluate(() => window.cartaoNoticia === document.querySelector(".home-dome-figma section button")));

    await ocultar();
    await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        teste.dados.get_launcher_news[0].titulo = "Notícia Dome editada";
        teste.dados.get_launcher_news.push({ ...teste.dados.get_launcher_news[0], id: "dome-2",
            titulo: "Nova notícia", publicadoEm: "2026-10-20T12:00:00Z" });
        teste.dados.get_worlds[0].name = "Mundo renomeado";
        teste.dados.get_instances[0].name = "Instância renomeada";
    });
    await abrir();
    await novidades.getByText("Nova notícia", { exact: true }).waitFor();
    await novidades.getByText("Notícia Dome editada", { exact: true }).waitFor();
    await recentes.getByText("Mundo renomeado", { exact: true }).waitFor();
    await recentes.getByText("Instância Instância renomeada", { exact: true }).waitFor();
    await conferirPreservacao();
    assert.equal(await novidades.getByText("Notícia Minecraft", { exact: true }).count(), 1);

    await ocultar();
    await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        teste.falhas = ["get_minecraft_news", "get_servers", "get_worlds"];
        teste.dados.get_launcher_news[0].titulo = "Dome atualizada com outra fonte indisponível";
    });
    await abrir();
    await novidades.getByText("Dome atualizada com outra fonte indisponível", { exact: true }).waitFor();
    await novidades.getByText("Notícia Minecraft", { exact: true }).waitFor();
    await recentes.getByText("Mundo renomeado", { exact: true }).waitFor();
    await conferirPreservacao();
    await ocultar();
    await pagina.evaluate(() => { window.verificacaoInicio.falhas.push("get_launcher_news"); });
    await abrir();
    await conferirPreservacao();

    await ocultar();
    await pagina.evaluate(() => {
        window.verificacaoInicio.falhas = [];
        window.verificacaoInicio.dados.get_launcher_news[0].titulo = "Resposta antiga";
    });
    await bloquear();
    await abrir();
    await pagina.waitForFunction(() => window.verificacaoInicio.pendentes.length >= 4);
    await ocultar();
    await pagina.evaluate(() => {
        window.respostasAntigas = window.verificacaoInicio.pendentes.splice(0);
        window.verificacaoInicio.bloqueados = [];
        window.verificacaoInicio.dados.get_launcher_news[0].titulo = "Resposta mais recente";
    });
    await abrir();
    await novidades.getByText("Resposta mais recente", { exact: true }).waitFor();
    await pagina.evaluate(() => window.respostasAntigas.forEach((resolver) => resolver()));
    await pagina.waitForTimeout(300);
    assert.equal(await novidades.getByText("Resposta antiga", { exact: true }).count(), 0);

    await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        teste.servidoresAnteriores = structuredClone(teste.dados.get_servers);
        teste.dados.get_servers = [];
        teste.dados.get_worlds = [];
        window.dispatchEvent(new Event("focus"));
    });
    await recentes.getByText("Instância renomeada", { exact: true }).waitFor();
    const instanciasAntesDoFoco = await pagina.evaluate(() => window.verificacaoInicio.consultas
        .filter((comando) => comando === "get_instances").length);
    await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        teste.dados.get_servers = teste.servidoresAnteriores;
        window.dispatchEvent(new Event("focus"));
    });
    await recentes.getByText("Servidor teste", { exact: true }).waitFor();
    assert.equal(await pagina.evaluate(() => window.verificacaoInicio.consultas
        .filter((comando) => comando === "get_instances").length), instanciasAntesDoFoco,
    "O servidor salvo no jogo deve aparecer ao recuperar o foco, mesmo sem reler as instâncias.");
    await pagina.evaluate(() => {
        window.verificacaoInicio.dados.get_servers[0].name = "Servidor alterado fora do launcher";
        document.dispatchEvent(new Event("visibilitychange"));
    });
    await recentes.getByText("Servidor alterado fora do launcher", { exact: true }).waitFor();
    await bloquear();
    await pagina.evaluate(() => {
        window.verificacaoInicio.dados.get_servers[0].name = "Servidor desatualizado";
        window.dispatchEvent(new Event("focus"));
    });
    await pagina.waitForFunction(() => window.verificacaoInicio.pendentes.length >= 2);
    await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        window.respostasAntigas = teste.pendentes.splice(0);
        teste.bloqueados = [];
        teste.dados.get_servers[0].name = "Servidor teste";
        window.dispatchEvent(new Event("focus"));
    });
    await recentes.getByText("Servidor teste", { exact: true }).waitFor();
    await pagina.evaluate(() => window.respostasAntigas.forEach((resolver) => resolver()));
    await pagina.waitForTimeout(300);
    assert.equal(await recentes.getByText("Servidor desatualizado", { exact: true }).count(), 0);

    const leiturasAntesDeOcultar = await pagina.evaluate(() => window.verificacaoInicio.consultas
        .filter((comando) => comando === "get_servers" || comando === "get_worlds").length);
    await recentes.getByTitle("Mais opções").first().click();
    await recentes.getByRole("button", { name: "Remover de Volte a jogar" }).click();
    assert.equal(await recentes.getByText("Servidor teste", { exact: true }).count(), 0);
    assert.equal(await pagina.evaluate(() => window.verificacaoInicio.consultas
        .filter((comando) => comando === "get_servers" || comando === "get_worlds").length), leiturasAntesDeOcultar);
    await ocultar();
    await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        teste.dados.get_worlds = [];
        teste.dados.get_servers = [];
        teste.dados.get_minecraft_news = [];
    });
    await abrir();
    await recentes.getByText("Instância renomeada", { exact: true }).waitFor();
    await pagina.waitForFunction(() => !document.querySelector(".home-dome-figma")
        .textContent.includes("Notícia Minecraft"));
    assert.equal(await recentes.getByText("Mundo renomeado", { exact: true }).count(), 0);
    assert.equal(await novidades.getByRole("button").count(), 2);
    await pagina.setViewportSize({ width: 960, height: 640 });
    await ocultar();
    await abrir();
    await novidades.getByText("Resposta mais recente", { exact: true }).waitFor();
    await pagina.goto(servidor.resolvedUrls.local[0] + "?falhaInicial", { waitUntil: "domcontentloaded" });
    const tentarNovamente = novidades.getByRole("button", { name: /Tentar novamente/ });
    await tentarNovamente.waitFor();
    await pagina.evaluate(() => { window.verificacaoInicio.falhas = []; });
    await tentarNovamente.click();
    await novidades.getByText("Notícia Minecraft", { exact: true }).waitFor();
    await novidades.getByText("Notícia Dome", { exact: true }).waitFor();
    await pagina.evaluate(() => localStorage.setItem("dome:volte-a-jogar:ocultos",
        JSON.stringify(["servidor-teste-teste.local-25565"])));
    await pagina.goto(servidor.resolvedUrls.local[0], { waitUntil: "domcontentloaded" });
    await recentes.getByText("Mundo teste", { exact: true }).waitFor();
    assert.equal(await recentes.getByText("Servidor teste", { exact: true }).count(), 1,
        "Uma ocultação antiga sem registro da partida não deve bloquear o servidor para sempre.");
    await recentes.getByTitle("Mais opções").first().click();
    await recentes.getByRole("button", { name: "Remover de Volte a jogar" }).click();
    assert.equal(await recentes.getByText("Servidor teste", { exact: true }).count(), 0);
    await pagina.reload({ waitUntil: "domcontentloaded" });
    await recentes.getByText("Mundo teste", { exact: true }).waitFor();
    assert.equal(await recentes.getByText("Servidor teste", { exact: true }).count(), 0,
        "Reabrir o launcher deve preservar a remoção enquanto não houver outra partida.");
    await pagina.evaluate(() => {
        window.verificacaoInicio.dados.get_instances[0].last_played = "2026-10-20T18:00:00Z";
        window.dispatchEvent(new CustomEvent("dome:instancias-atualizadas"));
    });
    await recentes.getByText("Servidor teste", { exact: true }).waitFor();
    assert.equal(await recentes.getByText("Mundo teste", { exact: true }).count(), 1);
    await pagina.getByRole("heading", { name: "Instância teste", exact: true }).click();
    const barraJogar = pagina.locator("footer").filter({ has: pagina.getByRole("button", { name: /^(LOGIN|JOGAR)$/ }) });
    await barraJogar.waitFor();
    await barraJogar.getByRole("button", { name: /^(LOGIN|JOGAR)$/ }).hover();
    const areas = await barraJogar.evaluate((barra) => {
        const botao = barra.querySelector('button');
        const retangulo = barra.getBoundingClientRect();
        const acao = botao.getBoundingClientRect();
        const informacoes = barra.querySelector('p').getBoundingClientRect();
        const pontos = [
            [retangulo.left + 2, retangulo.bottom - 2],
            [retangulo.right - 2, retangulo.bottom - 2],
            [informacoes.left + 2, informacoes.top + 2],
        ];
        return {
            fora: pontos.map(([x, y]) => barra.contains(document.elementFromPoint(x, y))),
            botao: botao.contains(document.elementFromPoint(acao.left + acao.width / 2, acao.top + acao.height / 2)),
        };
    });
    assert.deepEqual(areas.fora, [false, false, false], 'Laterais, faixa inferior e texto não interceptam o mouse.');
    assert.equal(areas.botao, true, 'O botão continua interativo.');
    const centralizado = await barraJogar.getByRole('button', { name: /^(LOGIN|JOGAR)$/ })
        .evaluate((botao) => {
            const area = botao.getBoundingClientRect();
            const barra = botao.parentElement.getBoundingClientRect();
            return { distancia: Math.abs(area.left + area.width / 2 - barra.left - barra.width / 2), fonte: getComputedStyle(botao).fontFamily, classe: botao.parentElement.className };
        });
    assert.ok(centralizado.distancia <= 1 && centralizado.fonte.includes('MinecraftTen'), JSON.stringify(centralizado));
    await barraJogar.getByRole('button', { name: /Op.*es da inst/ }).click();
    await barraJogar.getByRole('button', { name: 'Abrir pasta', exact: true }).click();
    assert(await pagina.evaluate(() => window.verificacaoInicio.consultas.includes('abrir_pasta_instancia')));
    assert.equal(await barraJogar.getByRole('button', { name: 'Abrir pasta', exact: true }).count(), 0);
    await pagina.route('https://api.modrinth.com/v2/project/pesquisa-pack**', (rota) => rota.fulfill({
        json: rota.request().url().endsWith('/version') ? [{
            id: 'v2', version_number: '2.0', game_versions: ['1.21.1'], loaders: ['fabric'],
            date_published: '2026-11-09T00:00:00Z',
            files: [{ url: 'https://example.com/pack.mrpack', filename: 'pack.mrpack', primary: true }],
        }] : { id: 'pesquisa-pack', title: 'Pacote pesquisado', slug: 'pesquisa-pack',
            project_type: 'modpack', body: 'Descrição do pacote' },
    }));
    await pagina.getByRole('button', { name: 'Explorar', exact: true }).click();
    const busca = pagina.getByPlaceholder('Pesquisar modpacks, mods, textures, shaders...');
    await busca.fill('Pacote específico');
    await pagina.getByText('Versão 2.0 · Minecraft 1.21.1', { exact: true }).waitFor();
    await pagina.waitForTimeout(600);
    const buscasAntes = await pagina.evaluate(() => window.verificacaoInicio.consultas
        .filter((comando) => comando === 'search_mods_online').length);
    await pagina.evaluate(() => { window.campoBuscaExplore = document.querySelector('input[placeholder^="Pesquisar modpacks"]'); });
    await pagina.getByRole('heading', { name: 'Pacote pesquisado', exact: true }).click();
    await pagina.getByRole('button', { name: 'Versões', exact: true }).click();
    await pagina.getByRole('group', { name: 'Versão 2.0', exact: true }).waitFor();
    await pagina.getByRole('button', { name: 'Voltar', exact: true }).first().click();
    await busca.waitFor();
    assert.equal(await busca.inputValue(), 'Pacote específico');
    assert(await pagina.evaluate(() => window.campoBuscaExplore ===
        document.querySelector('input[placeholder^="Pesquisar modpacks"]')));
    await pagina.waitForTimeout(600);
    assert.equal(await pagina.evaluate(() => window.verificacaoInicio.consultas
        .filter((comando) => comando === 'search_mods_online').length), buscasAntes,
        'Voltar do projeto deve preservar a pesquisa e os resultados sem repetir a busca.');
    console.log('Explorar no App: versão padrão visível, campo e resultados preservados após consultar versões e voltar.');
    await pagina.evaluate(() => {
        const teste = window.verificacaoInicio;
        const instancia = teste.dados.get_instances[0];
        teste.dados.get_instance_details = {
            ...instancia, mcType: instancia.mc_type, loaderType: 'Fabric',
        };
        teste.dados.list_instance_content = [];
        teste.dados.obter_conteudo_instalado_detalhado = [];
    });
    await barraJogar.getByRole('button', { name: /Op.*es da inst/ }).click();
    await barraJogar.getByRole('button', { name: /Gerenciar inst/ }).click();
    await pagina.getByRole('button', { name: 'Conteúdo', exact: true }).waitFor();
    assert.equal(await pagina.locator('footer').count(), 1);
    assert.equal(await pagina.locator('.launcher-painel-instancia').evaluate((painel) =>
        getComputedStyle(painel).backgroundColor), 'rgb(13, 13, 14)');
    await pagina.locator('footer').getByRole('button', { name: /Op.*es da inst/ }).click();
    await pagina.getByRole('button', { name: /Editar inst/ }).click();
    const edicao = pagina.getByRole('dialog', { name: /Editar inst/ });
    await edicao.waitFor();
    await edicao.getByRole('textbox', { name: /Nome da inst/ }).press('Escape');
    await edicao.waitFor({ state: 'hidden' });
    for (const tamanho of [{ width: 2000, height: 1100 }, { width: 960, height: 640 }]) {
        await pagina.setViewportSize(tamanho);
        const posicoes = await pagina.locator('footer').evaluate((rodape) => {
            const botao = rodape.querySelector('button');
            const acao = botao.getBoundingClientRect();
            const barra = botao.parentElement.getBoundingClientRect();
            const lista = document.getElementById('lista-conteudo-instancia').getBoundingClientRect();
            return { distancia: Math.abs(acao.left + acao.width / 2 - barra.left - barra.width / 2),
                sobrepoe: lista.bottom > rodape.getBoundingClientRect().top,
                larguraPagina: document.documentElement.scrollWidth };
        });
        assert.ok(posicoes.distancia <= 1);
        assert.equal(posicoes.sobrepoe, false);
        assert.ok(posicoes.larguraPagina <= tamanho.width);
    }
    console.log('Barra original reutilizada na instância: ação centralizada, fonte Minecraft, opções e lista sem sobreposição.');
    await pagina.evaluate(async () => {
        const { EVENTO_INSTANCIAS_ATUALIZADAS } = await import('/src/lib/eventosTransferenciaSocial.ts');
        const teste = window.verificacaoInicio;
        const [original] = teste.dados.get_instances;
        teste.dados.get_instances.push(...[2, 3, 4].map(numero => ({
            ...original, id: `execucao-${numero}`, name: `Instância ${numero}`, path: `instancias/execucao-${numero}`,
        })));
        teste.dados.get_running_instances = Object.fromEntries(
            teste.dados.get_instances.map(instancia => [instancia.id, true]),
        );
        window.dispatchEvent(new Event(EVENTO_INSTANCIAS_ATUALIZADAS));
    });
    const execucoes = pagina.locator('footer').getByRole('button', { name: '4 instâncias em execução' });
    await execucoes.click();
    const listaExecucoes = pagina.getByRole('list', { name: 'Instâncias em execução' });
    assert.equal(await listaExecucoes.getByRole('listitem').count(), 4);
    await listaExecucoes.getByRole('button', { name: 'Encerrar Instância 4', exact: true }).click();
    await pagina.locator('footer').getByRole('button', { name: '3 instâncias em execução' }).waitFor();
    assert.equal(await listaExecucoes.getByRole('listitem').count(), 3);
    await listaExecucoes.getByRole('button', { name: 'Encerrar Instância 3', exact: true }).click();
    await listaExecucoes.waitFor({ state: 'hidden' });
    await pagina.locator('footer').getByRole('button', { name: 'Instância 2 em execução' }).waitFor();
    assert.deepEqual(erros, []);
    console.log("Início verificado no App: DOM preservado, atualização silenciosa, dados novos/editados/removidos, " +
        "retorno ao foco/visibilidade, falhas parciais/totais, respostas atrasadas, ocultação sem releitura " +
        "e até a próxima partida, migração de ocultações antigas e consultas pausadas fora da aba.");
} catch (erro) {
    console.error(erro);
    if (pagina && !pagina.isClosed()) console.error("Conteúdo exibido:", await pagina.locator("body").innerText());
    process.exitCode = 1;
} finally {
    await navegador?.close();
    await servidor.close();
}
