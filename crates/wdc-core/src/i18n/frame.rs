//! App frame: agent strip, navigation, page titles and link error.

messages! {
    AppPause =>
        "Pause",
        "Pausar";
    AppResume =>
        "Resume",
        "Retomar";
    AppDisconnect =>
        "Disconnect",
        "Desconectar";
    AppAllow =>
        "Allow agents",
        "Permitir agentes";
    AppDecideLater =>
        "Decide later",
        "Decidir depois";
    AppThemeToLight =>
        "Use the light theme",
        "Usar o tema claro";
    AppThemeToDark =>
        "Use the dark theme",
        "Usar o tema escuro";
    AppLanguageIs =>
        "Language: {name}",
        "Idioma: {name}";
    AppLastCall =>
        "{call} · {status}",
        "{call} · {status}";
    AppScan =>
        "Scan",
        "Analisar";
    AppScanFaster =>
        "Scan faster",
        "Analisar mais rápido";
    AppScanFasterHint =>
        "Uses 4 threads, still in background mode. Same result, quicker on a cold disk, but it competes more with your other work.",
        "Usa 4 threads, ainda em modo em segundo plano. Mesmo resultado, mais rápido num disco frio, mas disputa mais com o seu outro trabalho.";
    AppWhereIsMySpace =>
        "Where is my space?",
        "Onde está meu espaço?";
    AppAgentConnected =>
        "Agent connected: {client}",
        "Agente conectado: {client}";
    AppNoAgent =>
        "No agent connected",
        "Nenhum agente conectado";
    AppAgentPausedBanner =>
        "Agent paused: its calls wait until you resume it.",
        "Agente pausado: as chamadas dele esperam até você retomar.";
    AppAgentsRefused =>
        "Agent disconnected. New agent connections are refused until you allow them.",
        "Agente desconectado. Novas conexões de agentes são recusadas até você permitir.";
    AppPauseAgent =>
        "Pause agent",
        "Pausar agente";
    AppResumeAgent =>
        "Resume agent",
        "Retomar agente";
    AppDisconnectAgent =>
        "Disconnect agent",
        "Desconectar agente";
    AppAllowAgents =>
        "Allow agent connections",
        "Permitir conexões de agentes";
    AppLinkUnavailable =>
        "Agent link unavailable: {error}",
        "Conexão com agentes indisponível: {error}";
    AppReadOnlyNote =>
        "Nothing on disk changes until you approve it here, and quarantined items can be restored.",
        "Nada no disco muda até você aprovar aqui, e itens na quarentena podem ser restaurados.";
    AppTabGrowth =>
        "What grew?",
        "O que cresceu?";
    AppTabSystem =>
        "System items",
        "Itens do sistema";
    AppTabExplain =>
        "Explain",
        "Explicar";
    AppTabPlan =>
        "Plan",
        "Plano";
    AppTabQuarantine =>
        "Quarantine",
        "Quarentena";
    AppTabPrograms =>
        "Programs",
        "Programas";
    NavSpace =>
        "Space",
        "Espaço";
    NavGrowth =>
        "Growth",
        "Crescimento";
    NavExplain =>
        "Explain",
        "Explicar";
    NavPlan =>
        "Plan",
        "Plano";
    NavQuarantine =>
        "Quarantine",
        "Quarentena";
    NavSystem =>
        "System",
        "Sistema";
    NavPrograms =>
        "Programs",
        "Programas";
    NavAgent =>
        "Agent",
        "Agente";
}
