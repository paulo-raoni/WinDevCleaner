//! Explain screen of the app.

messages! {
    AppExplainNoneTitle =>
        "Nothing explained yet",
        "Nada explicado ainda";
    AppExplainNone =>
        "Open a folder in Space and press “What is this folder?”, or let an agent explain one.",
        "Abra uma pasta em Espaço e clique em “O que é esta pasta?”, ou deixe um agente explicar uma.";
    AppExplainSeeFolders =>
        "See my folders",
        "Ver minhas pastas";
    AppExplainGoneTitle =>
        "There is nothing here",
        "Não há nada aqui";
    AppExplainCleanTitle =>
        "You can clean this",
        "Dá para limpar isto";
    AppExplainLeaveTitle =>
        "Leave this where it is",
        "Deixe isto onde está";
    AppExplainLinkTitle =>
        "This is only a link",
        "Isto é só um link";
    AppExplainYourselfTitle =>
        "You can delete this yourself",
        "Você mesmo pode apagar isto";
    AppExplainUnknownTitle =>
        "The app does not know what this is",
        "O app não sabe o que é isto";
    AppExplainProgramTitle =>
        "This belongs to its program",
        "Isto é do programa dele";
    AppExplainReportsTitle =>
        "The app only reports this",
        "O app só informa isto";
    AppExplainNotNowTitle =>
        "It cannot be cleaned as it is now",
        "Não dá para limpar do jeito que está";
    AppExplainActionable =>
        "A plan can move it to quarantine, where you can restore it.",
        "Um plano pode mover isto para a quarentena, de onde dá para restaurar.";
    AppExplainYourself =>
        "The app never deletes this. If you do, it cannot be undone.",
        "O app nunca apaga isto. Se você apagar, não dá para desfazer.";
    AppExplainInQuarantine =>
        "It is in the quarantine: restore it there.",
        "Está na quarentena: restaure por lá.";
    AppExplainSecrets =>
        "It may hold passwords or keys.",
        "Pode guardar senhas ou chaves.";
    AppExplainGit =>
        "It is a project with its history.",
        "É um projeto com o seu histórico.";
    AppExplainPersonal =>
        "It holds personal data.",
        "Guarda dados pessoais.";
    AppExplainDrive =>
        "It is a whole drive.",
        "É uma unidade inteira.";
    AppExplainDiskFile =>
        "It is a virtual disk or a mailbox file.",
        "É um disco virtual ou um arquivo de e-mail.";
    AppExplainSystem =>
        "Windows or your programs need it.",
        "O Windows ou os seus programas precisam disto.";
    AppExplainRootItself =>
        "The app looks inside this folder and never moves the folder itself.",
        "O app olha dentro desta pasta e nunca move a própria pasta.";
    AppExplainUpdate =>
        "It may be an update that is still to be installed.",
        "Pode ser uma atualização ainda por instalar.";
    AppExplainOpenOne =>
        "{names} is open. Close it and explain again.",
        "{names} está aberto. Feche e explique de novo.";
    AppExplainOpen =>
        "{names} are open. Close them and explain again.",
        "{names} estão abertos. Feche-os e explique de novo.";
    AppExplainCondition =>
        "A condition for cleaning it is not met.",
        "Falta uma condição para limpar isto.";
    AppExplainUnread =>
        "Part of it could not be read, so its size is not known.",
        "Parte não pôde ser lida, então o tamanho não é conhecido.";
    AppExplainNoGain =>
        "Deleting it would free nothing.",
        "Apagar não liberaria nada.";
    AppExplainOutOfReach =>
        "It is outside the folders the app may act in.",
        "Está fora das pastas onde o app pode agir.";
    AppExplainMore =>
        "{n} more under Details.",
        "Mais {n} em Detalhes.";
    AppExplainUnknown =>
        "It never touches what it does not know.",
        "Ele nunca mexe no que não conhece.";
    AppExplainProgram =>
        "Use the program's own setting.",
        "Use a opção do próprio programa.";
    AppExplainYourRule =>
        "The rule is yours: it never moves or deletes.",
        "A regra é sua: ela nunca move nem apaga.";
    AppExplainElsewhere =>
        "What it points to is somewhere else.",
        "O que ele aponta está em outro lugar.";
    AppExplainFolder =>
        "folder",
        "pasta";
    AppExplainFile =>
        "file",
        "arquivo";
    AppExplainLink =>
        "link",
        "link";
    AppExplainGoes =>
        "If it goes",
        "Se sair";
    AppExplainWhat =>
        "What it is",
        "O que é";
    AppExplainUndo =>
        "How to undo",
        "Como desfazer";
    AppExplainInFile =>
        "in 1 file",
        "em 1 arquivo";
    AppExplainInFiles =>
        "in {n} files",
        "em {n} arquivos";
    AppExplainFreed =>
        "Deleting it would free {size}.",
        "Apagar liberaria {size}.";
    AppExplainNotSafe =>
        "Not safe to say: a condition is not met.",
        "Não dá para garantir: falta uma condição.";
    AppExplainNoRule =>
        "No rule knows this item.",
        "Nenhuma regra conhece este item.";
    AppExplainRestore =>
        "Restore it from the quarantine, until you delete it for good.",
        "Restaure pela quarentena, até você apagar de vez.";
    AppExplainNoUndo =>
        "It cannot be undone.",
        "Não dá para desfazer.";
    AppExplainUntouched =>
        "The app does not touch it. What you delete by hand, it cannot restore.",
        "O app não mexe nisto. O que você apagar à mão, ele não restaura.";
    AppExplainDetails =>
        "Details",
        "Detalhes";
    AppExplainWhy =>
        "Why it is here",
        "Por que está aqui";
    AppExplainCostWhenMet =>
        "If it goes, once the conditions are met",
        "Se sair, com as condições atendidas";
    AppExplainHow =>
        "How to manage it",
        "Como gerenciar";
    AppExplainManual =>
        "Steps",
        "Passos";
    AppExplainSource =>
        "Source",
        "Fonte";
    AppExplainClass =>
        "Class and action",
        "Classe e ação";
    AppExplainRuleFile =>
        "Your rule",
        "Sua regra";
    AppExplainLocalRule =>
        "This rule comes from your file {file}, so it only reports: nothing is moved or deleted.",
        "Esta regra vem do seu arquivo {file}, por isso ela só informa: nada é movido nem apagado.";
    AppExplainConditions =>
        "Conditions",
        "Condições";
    AppExplainMet =>
        "Met",
        "Atendida";
    AppExplainNotMet =>
        "Not met",
        "Não atendida";
    AppExplainReasons =>
        "Why a plan cannot include it",
        "Por que um plano não pode incluir";
    AppExplainLinks =>
        "Files with more names",
        "Arquivos com mais nomes";
    AppExplainLinked =>
        "A file of {size} has {n} names. While one of them is outside this item, deleting the item frees nothing of that file.",
        "Um arquivo de {size} tem {n} nomes. Enquanto um deles estiver fora deste item, apagar o item não libera nada desse arquivo.";
    AppExplainOutside =>
        "outside this item",
        "fora deste item";
}
