//! The words of the item list: for each rule what an item is and what happens if it goes, and
//! the few sentences the list and its headings say around them. `{app}` is an editor's name.

messages! {
    ItemNamePip => "pip cache", "Cache do pip";
    ItemNameUv => "uv cache", "Cache do uv";
    ItemLineRedownload => "The next install downloads or builds it again", "A próxima instalação baixa ou monta de novo";
    ItemNamePlaywright => "Playwright download", "Download do Playwright";
    ItemLinePlaywright => "Downloaded again before the next test run", "Baixado de novo antes dos próximos testes";
    ItemNameTemp => "Old temporary item", "Item temporário antigo";
    ItemLineTemp => "Nothing changes for programs already closed", "Nada muda para programas já fechados";
    ItemNameNvidiaOta => "NVIDIA download", "Download da NVIDIA";
    ItemLineNvidiaOta => "The NVIDIA app downloads again what it needs", "O app da NVIDIA baixa de novo o que precisar";
    ItemNameShaders => "NVIDIA shader cache", "Cache de shaders da NVIDIA";
    ItemLineShaders => "Games and GPU apps stutter the first time they open", "Jogos e apps de GPU engasgam na primeira vez que abrem";
    ItemNameSteam => "Steam cache", "Cache do Steam";
    ItemLineSteam => "Store pages load slower once", "As páginas da loja abrem mais devagar uma vez";
    ItemNameEdge => "Edge cache", "Cache do Edge";
    ItemLineEdge => "Pages load a little slower once", "As páginas abrem um pouco mais devagar uma vez";
    ItemNameClaude => "Claude app data", "Dados do app Claude";
    ItemLineClaude => "The app breaks or downloads everything again", "O app quebra ou baixa tudo de novo";
    ItemNameObsolete => "Old {app} extension", "Extensão antiga do {app}";
    ItemLineObsolete => "{app} already replaced or removed it", "O {app} já a substituiu ou removeu";
    ItemNameStaging => "Unfinished {app} extension", "Extensão incompleta do {app}";
    ItemLineStaging => "Left by an install that did not finish", "Sobrou de uma instalação que não terminou";
    ItemNameInstalled => "{app} extension", "Extensão do {app}";
    ItemLineInstalled => "Removing it by hand breaks the extension", "Remover à mão quebra a extensão";
    ItemNameEditorCaches => "{app} cache", "Cache do {app}";
    ItemLineEditorCaches => "Starts slower once; extension packages download again if needed",
        "Abre mais devagar uma vez; pacotes de extensões são baixados de novo se preciso";
    ItemNameWorkspace => "{app} workspace data", "Dados de projetos do {app}";
    ItemLineWorkspace => "Open editors and local history are lost", "Editores abertos e histórico local se perdem";
    ItemNameCpptools => "C/C++ extension cache", "Cache da extensão C/C++";
    ItemLineCpptools => "The first suggestions of each project come slower once", "As primeiras sugestões de cada projeto demoram mais uma vez";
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
}
