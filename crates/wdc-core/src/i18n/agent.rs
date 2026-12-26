//! The Agent screen of the app.

messages! {
    AppActivity =>
        "Agent activity",
        "Atividade do agente";
    AppNoActivity =>
        "No activity yet.",
        "Nenhuma atividade ainda.";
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
    AppScreenNoAgent =>
        "No agent connected",
        "Nenhum agente conectado";
    AppScreenNoAgentLead =>
        "Connect Claude Code, Codex or another MCP client to `wdc mcp`.",
        "Conecte o Claude Code, o Codex ou outro cliente MCP ao `wdc mcp`.";
    AppScreenLinkError =>
        "Agents cannot connect",
        "Agentes não conseguem conectar";
    AppScreenPaused =>
        "{client} is paused",
        "{client}: pausado";
    AppScreenPausedLead =>
        "Its calls wait until you resume it.",
        "As chamadas esperam até você retomar.";
    AppScreenConnected =>
        "{client} is connected",
        "{client}: conectado";
    AppScreenConnectedLead =>
        "It can look and draft plans. Only you approve.",
        "Pode olhar e montar planos. Só você aprova.";
    AppScreenRefused =>
        "Agents are refused",
        "Agentes recusados";
    AppScreenRefusedLead =>
        "No agent can connect until you allow it.",
        "Nenhum agente conecta até você permitir.";
    AppScreenNow =>
        "Now",
        "Agora";
    AppScreenLastCall =>
        "Last call",
        "Última chamada";
    AppScreenList =>
        "Activity",
        "Atividade";
    AppCallScan =>
        "Scan {roots}",
        "Analisar {roots}";
    AppCallTree =>
        "Look at {path}",
        "Olhar {path}";
    AppCallDiff =>
        "Compare the last two scans",
        "Comparar as duas últimas análises";
    AppCallSystem =>
        "Read system items",
        "Ler itens do sistema";
    AppCallPrograms =>
        "Read installed programs",
        "Ler programas instalados";
    AppCallExplain =>
        "Explain {path}",
        "Explicar {path}";
    AppCallPlan =>
        "Draft a plan",
        "Montar um plano";
    AppCallQuarantine =>
        "Read the quarantine",
        "Ler a quarentena";
    AppCallApply =>
        "Ask for your approval",
        "Pedir sua aprovação";
    AppEventConnected =>
        "{client} connected",
        "{client} se conectou";
    AppEventDisconnected =>
        "{client} disconnected",
        "{client} se desconectou";
    AppEventPaused =>
        "{client} paused by you",
        "{client}: pausado por você";
    AppEventResumed =>
        "{client} resumed by you",
        "{client}: retomado por você";
    AppDetailAgent =>
        "Agent",
        "Agente";
    AppDetailTool =>
        "Tool",
        "Ferramenta";
    AppDetailTarget =>
        "Target",
        "Alvo";
    AppDetailResult =>
        "Result",
        "Resultado";
    AppDetailPlan =>
        "Plan",
        "Plano";
    AppDetailReason =>
        "Reason",
        "Motivo";
}
