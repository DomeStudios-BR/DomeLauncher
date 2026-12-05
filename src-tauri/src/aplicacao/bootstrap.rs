use super::*;
use tauri::Manager;

/// Use na entrada do executável desktop, passando o contexto gerado para a interface daquela compilação.
pub fn run(contexto: tauri::Context<tauri::Wry>) {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(janela) = app.get_webview_window("main") {
                let _ = janela.show();
                let _ = janela.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .manage(LauncherState::new())
        .manage(super::diagnostico_crash::EstadoDiagnosticos::default())
        .manage(crate::comandos::presenca_discord::EstadoDiscordPresence::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            crate::comandos::social_launcher::relatos_problemas::preparar_relato_problema,
            crate::comandos::social_launcher::relatos_problemas::enviar_relato_problema,
            crate::comandos::social_launcher::anexos_relatos::enviar_anexo_relato,
            crate::comandos::social_launcher::anexos_relatos::excluir_anexo_relato,
            super::instancias_basicas::get_instances,
            super::instancias_basicas::concluir_migracoes_iniciais,
            super::importacao_exportacao::listar_instancias_importaveis,
            super::importacao_exportacao::importar_instancias_externas,
            super::instancias_criacao::create_instance,
            super::migracao_instancias::migrar_versao_instancia,
            super::sincronizacao_instancias::aplicar_sincronizacao_instancias,
            super::lancamento_jogo::launch_instance,
            super::lancamento_jogo::launch_instance_to_server,
            super::instancias_basicas::get_minecraft_versions,
            super::instancias_criacao::get_loader_versions, // Busca versões de loaders (Fabric, Forge, NeoForge)
            super::instancias_basicas::delete_instance,
            super::instancias_basicas::abrir_pasta_instancia,
            super::instancias_basicas::open_browser,
            crate::auth::check_auth_status,
            crate::auth::logout, // Logout e limpeza de sessão
            crate::auth::esquecer_contas_e_reiniciar_onboarding,
            crate::auth::list_minecraft_accounts,
            crate::auth::switch_minecraft_account,
            crate::auth::remove_minecraft_account,
            crate::auth::refresh_token, // Renovar token automaticamente
            crate::auth_sisu::login_microsoft_sisu, // Novo fluxo unificado SISU
            crate::discord_social::login_discord_social,
            crate::skin::upload_skin, // Upload de skin
            crate::skin::obter_variante_skin_atual,
            crate::skin::obter_cosmeticos_skin,
            crate::skin::baixar_skin_atual,
            crate::skin::baixar_textura_minecraft,
            crate::skin::equipar_capa,
            // Gerenciador de mods
            super::mods_conteudo::search_mods_online,
            super::mods_conteudo::listar_categorias_busca_online,
            super::mods_conteudo::buscar_detalhes_projeto_curseforge,
            super::mods_conteudo::listar_versoes_projeto_curseforge,
            super::mods_conteudo::obter_versao_projeto_curseforge,
            super::mods_conteudo::obter_changelog_versao_curseforge,
            super::mods_conteudo::planejar_instalacao_conteudo,
            super::mods_conteudo::install_mod,
            super::mods_conteudo::install_project_file,
            super::mods_conteudo::install_curseforge_project_file,
            super::mods_conteudo::resolver_modpack_curseforge,
            super::mods_conteudo::get_installed_mods,
            super::mods_conteudo::get_installed_resourcepacks,
            super::mods_conteudo::get_installed_shaders,
            super::conteudo_instalado::obter_conteudo_instalado_detalhado,
            super::identificacao_mods::identificar_mods_instalados,
            super::conteudo_local::importar_conteudo_local,
            super::configuracoes_jogo::obter_configuracoes_jogo,
            super::configuracoes_jogo::salvar_configuracoes_jogo,
            // Gerenciamento de instâncias
            super::instancias_basicas::get_instance_details,
            super::instancias_basicas::listar_capturas_perfil,
            super::instancias_basicas::update_instance_name,
            super::instancias_basicas::update_instance_icon,
            super::instancias_basicas::update_instance_settings,
            super::instancias_basicas::rename_instance_folder,
            // Exportação / Importação de instâncias
            super::importacao_exportacao::exportar_instancia,
            // Gerenciamento de mundos
            crate::comandos::instancia_sistema::get_worlds,
            crate::comandos::instancia_sistema::get_servers,
            crate::comandos::instancia_sistema::ping_server,
            crate::comandos::instancia_sistema::add_server,
            crate::comandos::instancia_sistema::remove_server,
            crate::comandos::instancia_sistema::delete_world,
            crate::comandos::instancia_sistema::abrir_pasta_mundo,
            // Gerenciamento de logs
            crate::comandos::logs_instancia::get_log_files,
            crate::comandos::logs_instancia::obter_logs_relato_instancia,
            super::diagnostico_crash::obter_diagnostico_crash,
            crate::comandos::logs_instancia::get_log_content,
            crate::comandos::logs_instancia::delete_log_file,
            // Remoção de mods
            super::mods_conteudo::remove_mod,
            super::mods_conteudo::remove_project_file,
            super::mods_conteudo::toggle_project_file_enabled,
            // Monitoramento do Minecraft
            crate::comandos::instancia_sistema::is_instance_running,
            crate::comandos::instancia_sistema::get_running_instances,
            crate::comandos::instancia_sistema::kill_instance,
            // Modpacks
            crate::comandos::modpacks::save_modpack_info,
            crate::comandos::modpacks::install_modpack_files,
            crate::comandos::modpacks::importacao::importar_arquivo_biblioteca,
            crate::comandos::projetos_conteudo::listar_conteudos_versao_projeto,
            crate::comandos::atualizacao_modpacks::trocar_versao_modpack_publico,
            crate::comandos::modpacks::requisitos::obter_requisitos_modpack,
            crate::comandos::social_launcher::modpacks_dome::gerenciar_modpacks_dome,
            crate::comandos::social_launcher::modpacks_dome::enviar_midia_modpack_dome,
            crate::comandos::social_launcher::modpacks_dome::publicar_versao_modpack_dome,
            crate::comandos::social_launcher::modpacks_dome::instalar_modpack_dome,
            crate::comandos::modpacks::get_modpack_info,
            crate::comandos::modpacks::check_modpack_updates,
            crate::comandos::novidades_launcher::get_launcher_news,
            crate::comandos::noticias_minecraft::get_minecraft_news,
            crate::comandos::noticias_minecraft::get_minecraft_article,
            crate::comandos::social_launcher::get_launcher_friends,
            crate::comandos::social_launcher::search_launcher_friend_by_handle,
            crate::comandos::social_launcher::get_launcher_social_profile,
            crate::comandos::social_launcher::save_launcher_profile_presentation,
            crate::comandos::social_launcher::get_launcher_profile_comments,
            crate::comandos::social_launcher::post_launcher_profile_comment,
            crate::comandos::social_launcher::delete_launcher_profile_comment,
            crate::comandos::social_launcher::publicar_analise_modpack,
            crate::comandos::social_launcher::listar_analises_perfil,
            crate::comandos::social_launcher::listar_analises_projeto,
            crate::comandos::social_launcher::gerenciar_favoritos_projetos,
            crate::comandos::social_launcher::curtir_analise_modpack,
            crate::comandos::social_launcher::excluir_analise_modpack,
            crate::comandos::social_launcher::save_launcher_social_profile,
            crate::comandos::social_launcher::set_launcher_social_status,
            crate::comandos::social_launcher::send_launcher_friend_request_by_handle,
            crate::comandos::social_launcher::cancel_launcher_friend_request,
            crate::comandos::social_launcher::respond_launcher_friend_request,
            crate::comandos::social_launcher::remove_launcher_friend,
            crate::comandos::social_launcher::get_launcher_chat_messages,
            crate::comandos::social_launcher::send_launcher_chat_message,
            crate::comandos::social_launcher::link_launcher_minecraft_account,
            crate::comandos::social_launcher::unlink_launcher_minecraft_account,
            crate::comandos::social_launcher::export_launcher_social_sync_package,
            crate::comandos::social_launcher::obter_previa_pacote_social,
            crate::comandos::social_launcher::descartar_pacote_social,
            crate::comandos::social_launcher::operacoes_sociais::cancelar_transferencia_social_local,
            crate::comandos::social_launcher::gerenciar_transferencias_sociais,
            crate::comandos::social_launcher::gerenciar_compartilhamentos_sociais,
            crate::comandos::social_launcher::vinculos_sociais::revisar_atualizacao_compartilhada,
            crate::comandos::social_launcher::vinculos_sociais::desvincular_instancia_compartilhada,
            crate::comandos::social_launcher::upload_launcher_social_sync_package,
            crate::comandos::social_launcher::download_import_launcher_social_sync_package,
            crate::comandos::social_launcher::refresh_launcher_social_session,
            crate::comandos::social_launcher::exchange_launcher_minecraft_session,
            crate::comandos::social_launcher::logout_launcher_social,
            crate::launcher::carregar_sessao_social_local,
            crate::launcher::salvar_sessao_social_local,
            // Gerenciamento de Java e configurações
            crate::comandos::configuracoes_java::get_settings,
            crate::comandos::configuracoes_java::save_settings,
            crate::comandos::configuracoes_java::get_system_ram,
            crate::comandos::configuracoes_java::detect_java_installations,
            crate::comandos::configuracoes_java::install_java,
            crate::comandos::configuracoes_java::ensure_java_for_version,
            crate::comandos::configuracoes_java::get_required_java,
            super::instancias_basicas::reiniciar_aplicativo,
            crate::comandos::presenca_discord::atualizar_discord_presence,
            crate::comandos::presenca_discord::encerrar_discord_presence,
        ])
        .run(contexto)
        .expect("Erro ao executar o aplicativo Tauri");
}
