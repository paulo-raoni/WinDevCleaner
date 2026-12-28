//! Explain screen of the app.

messages! {
    AppExplainNone =>
        "Nothing explained yet. Press “?” next to a folder, or let an agent explain one.",
        "Nada explicado ainda. Clique em “?” ao lado de uma pasta, ou deixe um agente explicar uma.";
    AppExplainFolder =>
        "folder",
        "pasta";
    AppExplainFile =>
        "file",
        "arquivo";
    AppExplainLink =>
        "link",
        "link";
    AppExplainMissing =>
        "does not exist",
        "não existe";
    AppExplainFreed =>
        "Deleting it would free {size}.",
        "Apagar liberaria {size}.";
    AppExplainLinked =>
        "A file of {size} has {n} names. While one of them is outside this item, deleting the item frees nothing of that file.",
        "Um arquivo de {size} tem {n} nomes. Enquanto um deles estiver fora deste item, apagar o item não libera nada desse arquivo.";
    AppExplainOutside =>
        "outside this item",
        "fora deste item";
    AppExplainRule =>
        "Rule: {title}",
        "Regra: {title}";
    AppExplainRuleKind =>
        "Class: {class}. What can be done: {action}.",
        "Classe: {class}. O que dá para fazer: {action}.";
    AppExplainLocalRule =>
        "This rule comes from your file {file}, so it only reports: nothing is moved or deleted.",
        "Esta regra vem do seu arquivo {file}, por isso ela só informa: nada é movido nem apagado.";
    AppExplainUnknown =>
        "No rule knows this path, so the app only reports it and never acts on it. An agent can investigate it and propose a rule with its evidence.",
        "Nenhuma regra conhece este caminho, então o app só o relata e nunca mexe nele. Um agente pode investigar e propor uma regra com as evidências.";
    AppExplainWhy =>
        "Why it is here",
        "Por que está aqui";
    AppExplainSource =>
        "Source",
        "Fonte";
    AppExplainCost =>
        "Cost of removing it",
        "Custo de remover";
    AppExplainHow =>
        "How to manage it",
        "Como gerenciar";
    AppExplainManual =>
        "Steps to do it yourself (the app never deletes this)",
        "Passos para você fazer (o app nunca apaga isto)";
    AppExplainConditions =>
        "Conditions",
        "Condições";
    AppExplainMet =>
        "Met",
        "Atendida";
    AppExplainNotMet =>
        "Not met",
        "Não atendida";
    AppExplainActionable =>
        "A plan can include this item. Nothing changes now.",
        "Um plano pode incluir este item. Nada muda agora.";
    AppExplainNotActionable =>
        "A plan cannot include this item:",
        "Um plano não pode incluir este item:";
}
