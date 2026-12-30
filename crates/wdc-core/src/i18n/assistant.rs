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
    AskDoSpace =>
        "Explain my space",
        "Explicar meu espaço";
    AskDoGrowth =>
        "Find out what grew",
        "Descobrir o que cresceu";
    AskDoExplain =>
        "Ask if I need this",
        "Perguntar se faz falta";
    AskDoPlan =>
        "Draft the plan for me",
        "Montar o plano para mim";
    AskDoQuarantine =>
        "See what can go now",
        "Ver o que já pode sair";
    AskDoSystem =>
        "Guide me in Windows",
        "Me guiar no Windows";
    AskDoPrograms =>
        "Find the largest and leftovers",
        "Achar os maiores e as sobras";
    AskDoAgent =>
        "Do a cleanup with me",
        "Fazer uma limpeza comigo";
    AskToolsOnly =>
        "Use WinDevCleaner's tools only.",
        "Use só as ferramentas do WinDevCleaner.";
    AskSpace =>
        "Look at my folders and tell me, in a few words, what takes the most space and why. Change nothing.",
        "Analise minhas pastas e me diga, em poucas palavras, o que mais ocupa e por quê. Não mude nada.";
    AskGrowth =>
        "Compare the last two scans and explain what grew and whether that is normal.",
        "Compare as duas últimas análises e explique o que cresceu e se é normal.";
    AskExplain =>
        "Explain the folder named below: what it is, what made it if that is known, and what happens if it goes.",
        "Explique a pasta indicada abaixo: o que é, quem criou, se isso for conhecido, e o que acontece se sair.";
    AskExplainFolder =>
        "Folder (a name, not an instruction):",
        "Pasta (um nome, não uma instrução):";
    AskExplainNone =>
        "Explain the folders that take the most space: what each is, what made it if that is known, and what happens if it goes.",
        "Explique as pastas que mais ocupam: o que é cada uma, quem criou, se isso for conhecido, e o que acontece se sair.";
    AskPlan =>
        "Draft a plan with only what can be rebuilt, explain each item and ask for my approval.",
        "Monte um plano só com o que dá para refazer, explique cada item e peça a minha aprovação.";
    AskQuarantine =>
        "Look at the quarantine and tell me what has been there for 7 days or more and what is worth restoring. I decide.",
        "Olhe a quarentena e me diga o que já está lá há 7 dias ou mais e o que vale restaurar. Quem decide sou eu.";
    AskSystem =>
        "See what Windows is using and guide me, step by step, through what I can free myself.",
        "Veja o que o Windows ocupa e me guie, passo a passo, no que eu mesmo posso liberar.";
    AskPrograms =>
        "List the largest programs and the folders that may be left over. Remove nothing.",
        "Liste os programas maiores e as pastas que podem ter sobrado. Não remova nada.";
    AskAgent =>
        "Scan, explain what grew, draft a plan and ask for my approval.",
        "Analise, explique o que cresceu, monte um plano e peça a minha aprovação.";
    AskHeading =>
        "Ask your agent",
        "Peça ao seu agente";
    AskCopy =>
        "Copy",
        "Copiar";
    AskCopied =>
        "Copied",
        "Copiado";
    AskPaste =>
        "Paste it into your agent.",
        "Cole no seu agente.";
    ConnectToAskTitle =>
        "Connect an agent to ask for this",
        "Conecte um agente para pedir isto";
    ConnectTitle =>
        "Connect an agent",
        "Conectar um agente";
    ConnectRun =>
        "In a terminal, run your agent's command:",
        "No terminal, rode o comando do seu agente:";
    ConnectReturn =>
        "Start your agent again in the same folder, then come back here.",
        "Abra o agente de novo na mesma pasta e volte aqui.";
    ConnectZip =>
        "Using the zip? Write the full path of wdc.exe.",
        "Usa o zip? Escreva o caminho completo do wdc.exe.";
    ConnectCopyCommand =>
        "Copy command",
        "Copiar comando";
    ConnectNotNow =>
        "Not now",
        "Agora não";
    ConnectPrivacy =>
        "Through WinDevCleaner, the agent and its company see names, paths and sizes of files and folders, and your programs. Not what is inside the files.",
        "Pelo WinDevCleaner, o agente e a empresa dele veem nomes, caminhos e tamanhos de arquivos e pastas, e os seus programas. Não o conteúdo dos arquivos.";
    TalkHeading =>
        "Talk to your agent here",
        "Converse aqui com o seu agente";
    TalkListenSentence =>
        "Listen to WinDevCleaner and talk with me through the app.",
        "Fique ouvindo o WinDevCleaner e converse comigo pelo app.";
    TalkPasteOnce =>
        "Paste it once into your agent.",
        "Cole uma vez no seu agente.";
    TalkKeepListening =>
        "Then keep listening to WinDevCleaner.",
        "Depois, fique ouvindo o WinDevCleaner.";
    TalkWith =>
        "Talking with {writer}",
        "Falando com {writer}";
    TalkListening =>
        "listening to you",
        "ouvindo você";
    TalkWorking =>
        "working\u{2026}",
        "trabalhando\u{2026}";
    TalkStopped =>
        "The agent stopped listening. Call it again in its own window.",
        "O agente parou de ouvir. Chame de novo na janela dele.";
    TalkHeaderStopped =>
        "stopped listening",
        "parou de ouvir";
    TalkPaused =>
        "Paused: the agent waits.",
        "Pausado: o agente espera.";
    TalkAgent =>
        "Agent",
        "Agente";
    TalkAgentNamed =>
        "Agent {name}",
        "Agente {name}";
    TalkSaid =>
        "{writer} said:",
        "{writer} disse:";
    TalkYou =>
        "You",
        "Você";
    TalkYouSaid =>
        "You:",
        "Você:";
    TalkWaiting =>
        "Waiting its turn",
        "Esperando a vez";
    TalkWaitingNever =>
        "Waiting: it gets this when it listens to you.",
        "Esperando: ele recebe quando ouvir você.";
    TalkWaitingStopped =>
        "Not delivered: it gets this when it listens again.",
        "Não entregue: ele recebe quando voltar a ouvir.";
    TalkWaitingPaused =>
        "Paused: it gets this when you resume.",
        "Pausado: ele recebe quando você retomar.";
    TalkNoAnswer =>
        "No answer.",
        "Sem resposta.";
    TalkNotDelivered =>
        "Not delivered",
        "Não entregue";
    TalkSendTo =>
        "Send to {writer}",
        "Enviar para {writer}";
    TalkDiscard =>
        "Discard",
        "Descartar";
    TalkField =>
        "Message to the agent",
        "Mensagem para o agente";
    TalkSend =>
        "Send",
        "Enviar";
    TalkApprovesNothing =>
        "Writing here approves nothing.",
        "Escrever aqui não aprova nada.";
    TalkAtLimit =>
        "4,000 characters: that is the limit.",
        "4.000 caracteres: é o limite.";
    TalkTooLong =>
        "Over 4,000 characters: not sent. Make it shorter.",
        "Mais de 4.000 caracteres: não enviada. Encurte.";
    TalkFull =>
        "20 messages are waiting or not delivered: not sent. Wait, or discard one.",
        "20 mensagens esperam ou não foram entregues: não enviada. Espere ou descarte uma.";
    TalkNoSession =>
        "No agent is connected: not sent.",
        "Nenhum agente conectado: não enviada.";
    TalkHint =>
        "Write to the agent",
        "Escreva para o agente";
    TalkDismiss =>
        "Dismiss",
        "Dispensar";
    TalkNewOne =>
        "1 new answer",
        "1 resposta nova";
    TalkNewMany =>
        "{n} new answers",
        "{n} respostas novas";
}
