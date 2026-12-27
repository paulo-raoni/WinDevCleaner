//! The words of the item list: for each rule what an item is and what happens if it goes, and
//! the few sentences the list and its headings say around them. `{app}` is an editor's name.

messages! {
    ItemNamePip => "pip cache", "Cache do pip";
    ItemNameUv => "uv cache", "Cache do uv";
    ItemLinePip => "pip downloads or builds it again when needed.", "O pip baixa ou monta de novo quando precisar.";
    ItemLineUv => "uv downloads or builds it again when needed.", "O uv baixa ou monta de novo quando precisar.";
    ItemNamePlaywright => "Playwright download", "Download do Playwright";
    ItemLinePlaywright => "Playwright downloads again what the next tests need.", "O Playwright baixa de novo o que os próximos testes precisarem.";
    ItemNameTemp => "Old temporary item", "Item temporário antigo";
    ItemLineTemp => "Unchanged for over 7 days. The contents do not come back.", "Parado há mais de 7 dias. O conteúdo não volta.";
    ItemNameNvidiaOta => "NVIDIA download", "Download da NVIDIA";
    ItemLineNvidiaOta => "The NVIDIA app downloads again what it needs", "O app da NVIDIA baixa de novo o que precisar";
    ItemNameShaders => "NVIDIA shader cache", "Cache de shaders da NVIDIA";
    ItemLineShaders => "Rebuilt when needed; each game stutters on its first start.", "Recriado quando preciso; cada jogo engasga na primeira vez.";
    ItemNameSteam => "Steam cache", "Cache do Steam";
    ItemLineSteam => "Steam rebuilds it; store pages load slower once.", "O Steam recria; as páginas da loja abrem mais devagar uma vez.";
    ItemNameEdge => "Edge cache", "Cache do Edge";
    ItemLineEdge => "Edge rebuilds it; pages load slower once.", "O Edge recria; as páginas abrem mais devagar uma vez.";
    ItemNameClaude => "Claude app data", "Dados do app Claude";
    ItemLineClaude => "The app breaks or downloads everything again", "O app quebra ou baixa tudo de novo";
    ItemNameObsolete => "Old {app} extension", "Extensão antiga do {app}";
    ItemLineObsolete => "{app} no longer uses it. Nothing is lost.", "O {app} não usa mais. Nada se perde.";
    ItemNameStaging => "Unfinished {app} extension", "Extensão incompleta do {app}";
    ItemLineStaging => "Left by an install that did not finish. Nothing is lost.", "Sobra de uma instalação que não terminou. Nada se perde.";
    ItemNameInstalled => "{app} extension", "Extensão do {app}";
    ItemLineInstalled => "Removing it by hand breaks the extension", "Remover à mão quebra a extensão";
    ItemNameEditorCaches => "{app} cache", "Cache do {app}";
    ItemLineEditorCaches => "{app} rebuilds or downloads it again; it opens slower once.",
        "O {app} monta ou baixa de novo; abre mais devagar uma vez.";
    ItemNameWorkspace => "{app} workspace data", "Dados de projetos do {app}";
    ItemLineWorkspace => "Open editors and local history are lost", "Editores abertos e histórico local se perdem";
    ItemNameCpptools => "C/C++ extension cache", "Cache da extensão C/C++";
    ItemLineCpptools => "Rebuilt when a project opens; the first suggestions are slower once.", "Recriado ao abrir o projeto; as primeiras sugestões demoram mais uma vez.";
    ItemNameComponentStore => "Windows components", "Componentes do Windows";
    ItemLineComponentStore => "Breaks Windows updates and repairs", "Quebra atualizações e reparos do Windows";
    ItemNameWindowsOld => "Previous Windows", "Windows anterior";
    ItemLineWindowsOld => "There is no going back to the previous version", "Não dá para voltar à versão anterior";
    ItemNamePackageCache => "Program installers", "Instaladores de programas";
    ItemLinePackageCache => "Repairing or uninstalling programs fails", "Reparar ou desinstalar programas falha";
    ItemNameWindows => "Windows folder", "Pasta do Windows";
    ItemLineWindows => "Breaks Windows", "Quebra o Windows";
    ItemNameUnknown => "Unknown item", "Item desconhecido";
    ItemLineUnknownLeft => "No rule knows this item", "Nenhuma regra conhece este item";
    ItemLineUnknown => "No rule knows this item, so it is not touched", "Nenhuma regra conhece este item, então ele não é alterado";
    ItemStays => "Stays where it is", "Fica onde está";
    ItemFreesUpTo => "Frees up to {bytes}", "Libera até {bytes}";
    AppPlanCanFree => "{size} can be cleaned up", "Dá para limpar {size}";
    AppPlanCanFreeNothing => "Nothing here can be cleaned up", "Nada aqui dá para limpar";
    AppResultListMoved => "Moved to quarantine: {n}", "Movidos para a quarentena: {n}";
    AppResultListDeleted => "Deleted for good: {n}", "Apagados de vez: {n}";
    ItemLineTempMove => "Unchanged for over 7 days. Closed programs do not need it.",
        "Parado há mais de 7 dias. Programas já fechados não precisam dele.";
    ItemNamesTemp => "Old temporary items", "Itens temporários antigos";
    ItemNamesPlaywright => "Playwright downloads", "Downloads do Playwright";
    ItemNamesNvidiaOta => "NVIDIA downloads", "Downloads da NVIDIA";
    ItemNamesObsolete => "Old {app} extensions", "Extensões antigas do {app}";
    ItemNamesStaging => "Unfinished {app} extensions", "Extensões incompletas do {app}";
    ItemNamesInstalled => "{app} extensions", "Extensões do {app}";
    ItemsFolders => "{n} folders. ", "{n} pastas. ";
    ItemsFiles => "{n} files. ", "{n} arquivos. ";
    ItemsMixed => "{n} items. ", "{n} itens. ";
}
