import { invoke } from '@tauri-apps/api/core';
import { CONFIGURACAO_SOCIAL } from '../lib/configuracaoSocial';

export function consultarModpacksDome<T>(
    acao: 'buscar' | 'detalhes' | 'versoes' | 'minhas-versoes' | 'permissao' | 'meus' | 'criar' | 'editar'
        | 'retirar' | 'excluir' | 'excluir-versao' | 'projetos' | 'enviar' | 'moderar'
        | 'buscar-servidores' | 'criar-servidor' | 'editar-servidor',
    id?: string,
    dados?: Record<string, unknown>,
): Promise<T> {
    return invoke<T>('gerenciar_modpacks_dome', {
        apiBaseUrl: CONFIGURACAO_SOCIAL.apiBaseUrl,
        acao,
        id: id ?? null,
        dados: dados ?? null,
    });
}

export type EstadoProjetoDome = 'rascunho' | 'pendente' | 'publicado' | 'rejeitado' | 'retirado';

export const rotulosProjetoDome: Record<EstadoProjetoDome, string> = {
    rascunho: 'Rascunho',
    pendente: 'Em análise',
    publicado: 'Publicado',
    rejeitado: 'Rejeitado',
    retirado: 'Retirado',
};

export interface ModpackDome {
    id: string;
    title: string;
    description: string;
    body: string;
    icon_url: string;
    publicado: boolean;
    estado: EstadoProjetoDome;
    motivo?: string;
}

export interface ProjetoDome extends ModpackDome {
    tipo: 'modpack' | 'servidor';
    endereco?: string;
    author: string;
    dono: string;
    revisao: string;
    versoes: { numero: string; minecraft: string; loader: string }[];
}

export interface ListaProjetosDome {
    podeModerar: boolean;
    permitido: boolean;
    perfilId: string;
    projetos: ProjetoDome[];
}

export interface VersaoModpackDome {
    id: string;
    version_number: string;
    changelog: string;
    version_type: 'release' | 'beta' | 'alpha';
    game_versions: string[];
    loaders: string[];
}
