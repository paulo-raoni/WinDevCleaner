//! The assistant: the tile "Help" beside the navigation, the panel with the written help, and
//! its section of Settings. The answers are the app's own and are checked against what it does.

messages! {
    AssistTitle =>
        "Assistant",
        "Assistente";
    AssistHelp =>
        "Help",
        "Ajuda";
    AssistOpen =>
        "Open the assistant",
        "Abrir o assistente";
    AssistHint =>
        "If you like, ask for help here.",
        "Se quiser, peça ajuda aqui.";
    AssistAgentConnected =>
        "An agent is connected.",
        "Há um agente conectado.";
    AssistClose =>
        "Close the assistant",
        "Fechar o assistente";
    AssistDock =>
        "Dock to the right",
        "Fixar à direita";
    AssistUndock =>
        "Undock",
        "Soltar";
    AssistMove =>
        "Move the assistant",
        "Mover o assistente";
    AssistLeft =>
        "Left",
        "Esquerda";
    AssistCentre =>
        "Centre",
        "Centro";
    AssistRight =>
        "Right (default place)",
        "Direita (lugar padrão)";
    AssistHelpHeading =>
        "Help for this app",
        "Ajuda deste app";
    AssistReady =>
        "Ready answers from the app, no AI.",
        "Respostas prontas do app, sem IA.";
    AssistConnect =>
        "Connect an agent",
        "Conectar um agente";
    AssistShow =>
        "Show the assistant",
        "Mostrar o assistente";
    AssistCloses =>
        "Close by itself",
        "Fechar sozinho";
    AssistOneMinute =>
        "1 minute",
        "1 minuto";
    AssistFiveMinutes =>
        "5 minutes",
        "5 minutos";
    AssistNever =>
        "Never",
        "Nunca";
    AssistShortcut =>
        "Shortcut",
        "Atalho";
    AssistShortcutKey =>
        "F1",
        "F1";
    AssistShortcutSays =>
        "opens and closes",
        "abre e fecha";
    AssistSettingsLink =>
        "Assistant settings",
        "Configurações do assistente";
    AssistQScan =>
        "Does scanning change anything?",
        "Analisar muda alguma coisa?";
    AssistAScan =>
        "Nothing in your folders. It reads names and sizes and saves the result.",
        "Nada nas suas pastas. Lê nomes e tamanhos e guarda o resultado.";
    AssistQWhichSize =>
        "Which size is shown here?",
        "Que tamanho aparece aqui?";
    AssistAWhichSize =>
        "The size each folder takes on disk.",
        "O tamanho que cada pasta ocupa no disco.";
    AssistQAmber =>
        "What is the amber part?",
        "O que é a parte âmbar?";
    AssistAAmber =>
        "The quarantine, when it holds something. It still takes disk space.",
        "A quarentena, quando há algo nela. Ainda ocupa o disco.";
    AssistQSince =>
        "Since when is this compared?",
        "Desde quando é a comparação?";
    AssistASince =>
        "Since the previous scan of the same folders.",
        "Desde a análise anterior das mesmas pastas.";
    AssistQGrowth =>
        "Is growth a problem?",
        "Crescer é um problema?";
    AssistAGrowth =>
        "Not always: caches grow with use.",
        "Nem sempre: caches crescem com o uso.";
    AssistQGrowthDeletes =>
        "Does this delete anything?",
        "Isto apaga algo?";
    AssistAGrowthDeletes =>
        "No. This screen only shows what changed.",
        "Não. Esta tela só mostra o que mudou.";
    AssistQExplainFrom =>
        "Where does the explanation come from?",
        "De onde vem a explicação?";
    AssistAExplainFrom =>
        "From what the app knows about each kind of folder.",
        "Do que o app sabe sobre cada tipo de pasta.";
    AssistQSafe =>
        "Is cleaning safe?",
        "Limpar é seguro?";
    AssistASafe =>
        "Only what the app says can be cleaned. You choose: quarantine first, or delete for good.",
        "Só o que o app diz que dá para limpar. Você escolhe: quarentena antes, ou apagar de vez.";
    AssistQExplainChanges =>
        "Does explaining change anything?",
        "Explicar muda algo?";
    AssistAExplainChanges =>
        "No. Nothing is moved or deleted.",
        "Não. Nada é movido nem apagado.";
    AssistQQuarantineIs =>
        "What is the quarantine?",
        "O que é a quarentena?";
    AssistAQuarantineIs =>
        "A place you can bring things back from. It still takes disk space.",
        "Um lugar de onde você traz de volta. Ela ainda ocupa o disco.";
    AssistQFreesNow =>
        "How much does it free now?",
        "Quanto libera agora?";
    AssistAFreesNow =>
        "Moving frees 0 GB. Space returns only when you delete.",
        "Mover libera 0 GB. O espaço só volta quando você apaga.";
    AssistQApprove =>
        "Who can approve?",
        "Quem pode aprovar?";
    AssistAApprove =>
        "Only you. An agent never approves.",
        "Só você. Um agente nunca aprova.";
    AssistQWhenDelete =>
        "When can I delete?",
        "Quando posso apagar?";
    AssistAWhenDelete =>
        "After 7 days. Caches and leftovers may go earlier if you saw every reason.",
        "Depois de 7 dias. Caches e sobras podem ir antes, se você viu todos os motivos.";
    AssistQTakesSpace =>
        "Does it take space?",
        "Ela ocupa espaço?";
    AssistATakesSpace =>
        "Yes. It frees 0 GB until you delete.",
        "Sim. Libera 0 GB até você apagar.";
    AssistQUndone =>
        "Can it be undone?",
        "Dá para desfazer?";
    AssistAUndone =>
        "Restore works if the original place is free. Deleting for good cannot be undone.",
        "Restaurar funciona se o lugar original estiver livre. Apagar de vez não tem volta.";
    AssistQCleansWindows =>
        "Does the app clean Windows?",
        "O app limpa o Windows?";
    AssistACleansWindows =>
        "No. You free it in Windows itself; the app shows how.",
        "Não. Você libera no próprio Windows; o app mostra como.";
    AssistQNotMeasured =>
        "Why \"not measured\"?",
        "Por que \"não medido\"?";
    AssistANotMeasured =>
        "Only an administrator can, or it could not be read.",
        "Só um administrador consegue, ou não deu para ler.";
    AssistQReadingChanges =>
        "Does reading change anything?",
        "A análise muda algo?";
    AssistAReadingChanges =>
        "No. It only reads.",
        "Não. Ela só lê.";
    AssistQUninstalls =>
        "Does the app uninstall programs?",
        "O app desinstala programas?";
    AssistAUninstalls =>
        "No. It never removes programs, it only shows them.",
        "Não. Ele nunca remove programas, só mostra.";
    AssistQProgramSizes =>
        "Where do sizes come from?",
        "De onde vêm os tamanhos?";
    AssistAProgramSizes =>
        "From the installers. They are not measured.",
        "Dos instaladores. Não são medidos.";
    AssistQLeftover =>
        "What is a leftover?",
        "O que é uma sobra?";
    AssistALeftover =>
        "A folder that may belong to an uninstalled program.",
        "Uma pasta que pode ser de um programa desinstalado.";
    AssistQAgentCan =>
        "What can the agent do?",
        "O que o agente pode fazer?";
    AssistAAgentCan =>
        "Look and plan. Only you approve.",
        "Olhar e planejar. Só você aprova.";
    AssistQPause =>
        "What is Pause?",
        "O que é Pausar?";
    AssistAPause =>
        "The agent's calls wait.",
        "As chamadas do agente ficam esperando.";
    AssistQDisconnect =>
        "What is Disconnect?",
        "O que é Desconectar?";
    AssistADisconnect =>
        "The app refuses agents until you allow them again.",
        "O app recusa agentes até você permitir de novo.";
}
