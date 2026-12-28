//! The Agent screen of the app.

messages! {
    AppActivity =>
        "Agent activity",
        "Atividade do agente";
    AppNoActivity =>
        "No agent activity yet. Connect Claude Code, Codex or another MCP client to `wdc mcp`.",
        "Nenhuma atividade de agente ainda. Conecte o Claude Code, o Codex ou outro cliente MCP ao `wdc mcp`.";
    AppStatusRunning =>
        "running",
        "em andamento";
    AppStatusWaiting =>
        "waiting (agent paused)",
        "esperando (agente pausado)";
    AppStatusWaitingForYou =>
        "waiting for you",
        "esperando você";
    AppStatusDone =>
        "done",
        "concluído";
    AppStatusFailed =>
        "failed",
        "falhou";
    AppStatusInfo =>
        "info",
        "info";
    AppActConnected =>
        "connected",
        "conectou";
    AppActDisconnected =>
        "disconnected: {reason}",
        "desconectou: {reason}";
    AppActScanning =>
        "scanning {roots}",
        "analisando {roots}";
    AppActTree =>
        "looking at {path}",
        "olhando {path}";
    AppActScanResult =>
        "{size} in {files} files",
        "{size} em {files} arquivos";
    AppGoneByYou =>
        "you disconnected it here",
        "você o desconectou aqui";
    AppGoneClosed =>
        "the agent closed the connection",
        "o agente fechou a conexão";
    AppGoneEnded =>
        "the agent ended the session",
        "o agente encerrou a sessão";
    AppGoneInvalid =>
        "the agent sent an invalid message",
        "o agente enviou uma mensagem inválida";
    AppActPaused =>
        "paused by you",
        "pausado por você";
    AppActResumed =>
        "resumed by you",
        "retomado por você";
    AppActDiff =>
        "comparing the last two scans",
        "comparando as duas últimas análises";
    AppActSystem =>
        "reading system items",
        "lendo itens do sistema";
    AppActExplain =>
        "explaining {path}",
        "explicando {path}";
    AppActPlan =>
        "drafting a plan",
        "montando um plano";
    AppActQuarantine =>
        "reading the quarantine",
        "lendo a quarentena";
    AppActRequestApply =>
        "asking you to approve plan {hash}",
        "pedindo sua aprovação do plano {hash}";
    AppActPrograms =>
        "reading installed programs",
        "lendo programas instalados";
    AppActProgramsResult =>
        "{n} programs, {left} leftover candidates",
        "{n} programas, {left} pastas candidatas";
}
