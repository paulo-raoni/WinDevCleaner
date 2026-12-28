//! "Where is my space?": the ring, the list of folders, the scan as it advances and its details.

messages! {
    AppScanning =>
        "Scanning in background mode... {files} files, {size}",
        "Analisando em segundo plano... {files} arquivos, {size}";
    AppScanSummary =>
        "{size} on disk in {files} and {dirs} ({secs} s)",
        "{size} em disco em {files} e {dirs} ({secs} s)";
    AppScanningOne =>
        "Scanning in background mode... 1 file, {size}",
        "Analisando em segundo plano... 1 arquivo, {size}";
    AppMoreItems =>
        "... and {n} more",
        "... e mais {n}";
    AppHumanScan =>
        "you",
        "você";

    AppSpaceMoreThanHalf =>
        "{name} takes more than half",
        "{name} ocupa mais da metade";
    AppSpaceFilesMoreThanHalf =>
        "Loose files take more than half",
        "Arquivos soltos ocupam mais da metade";
    AppSpaceTwoMoreThanHalf =>
        "{a} and {b} take more than half",
        "{a} e {b} ocupam mais da metade";
    AppSpaceAndFilesMoreThanHalf =>
        "{a} and loose files take more than half",
        "{a} e arquivos soltos ocupam mais da metade";
    AppSpaceAllIn =>
        "Everything read is in {name}",
        "Tudo o que foi lido está em {name}";
    AppSpaceSpread =>
        "What was read is spread over many folders",
        "O que foi lido está espalhado em várias pastas";
    AppSpaceNothing =>
        "Nothing was found to measure",
        "Nada foi encontrado para medir";
    AppSpaceNested =>
        "Folders inside one another were read",
        "Foram lidas pastas dentro de outras";
    AppSpaceStopped =>
        "The scan stopped before the end",
        "A análise parou antes do fim";

    AppSpaceSizeRead =>
        "{size} read",
        "{size} lidos";
    AppSpaceSizeReadNotPersonal =>
        "{size} read, without your personal folders",
        "{size} lidos, sem suas pastas pessoais";
    AppSpaceReadUntil =>
        "{size} read until then.",
        "{size} lidos até ali.";
    AppSpaceUnread =>
        "{n} folders could not be read.",
        "{n} pastas não puderam ser lidas.";
    AppSpaceUnreadOne =>
        "One folder could not be read.",
        "Uma pasta não pôde ser lida.";

    AppSpaceLoose =>
        "Loose files",
        "Arquivos soltos";
    AppSpaceOther =>
        "{n} other items",
        "Mais {n} itens";
    AppSpaceOtherOne =>
        "1 other item",
        "Mais 1 item";
    AppSpaceSegmentName =>
        "{name}, {size}, {percent}, {i} of {n}",
        "{name}, {size}, {percent}, {i} de {n}";
    AppSpaceHeldName =>
        "Quarantine: {size}, still on the disk",
        "Quarentena: {size}, ainda no disco";
    AppSpaceRingName =>
        "Ring of the folders read. {centre} {under}",
        "Anel das pastas analisadas. {centre} {under}";

    AppSpaceFreeOn =>
        "free on {volume}",
        "livres em {volume}";
    AppSpaceAmber =>
        "In amber, the quarantine: {size}",
        "Em âmbar, a quarentena: {size}";
    AppSpaceQuarantine =>
        "Quarantine: {size}",
        "Quarentena: {size}";
    AppSpaceReadWord =>
        "read",
        "lidos";
    AppSpaceInFolder =>
        "in this folder",
        "nesta pasta";

    AppSpaceSee =>
        "See what can be cleaned",
        "Ver o que dá para limpar";
    AppSpaceAgain =>
        "Scan again",
        "Analisar de novo";
    AppSpaceWhat =>
        "What is this folder?",
        "O que é esta pasta?";
    AppSpaceAbout =>
        "About this scan",
        "Sobre esta análise";
    AppSpaceWhere =>
        "Where it is",
        "Onde fica";
    AppSpaceAll =>
        "All folders",
        "Todas as pastas";
    AppSpaceBackTo =>
        "Back to {name}",
        "Voltar para {name}";

    AppSpaceFirstTitle =>
        "See where your space is",
        "Veja onde está o seu espaço";
    AppSpaceFirstLead =>
        "Reading changes nothing on your disk.",
        "A leitura não muda nada no seu disco.";

    AppSpaceScanningTitle =>
        "Scanning...",
        "Analisando...";
    AppSpaceReady =>
        "{done} of {n} folders",
        "{done} de {n} pastas";
    AppSpaceReadyUnchanged =>
        "{done} of {n} folders. Nothing changes on your disk.",
        "{done} de {n} pastas. Nada muda no disco.";
    AppSpaceReadyOne =>
        "{done} of 1 folder",
        "{done} de 1 pasta";
    AppSpaceReadyUnchangedOne =>
        "{done} of 1 folder. Nothing changes on your disk.",
        "{done} de 1 pasta. Nada muda no disco.";
    AppSpaceReading =>
        "reading",
        "lendo";
    AppSpaceReadingName =>
        "Reading {name}",
        "Lendo {name}";
    AppSpaceFiles =>
        "{n} files",
        "{n} arquivos";
    AppSpaceFileOne =>
        "1 file",
        "1 arquivo";
    AppSpaceFolders =>
        "{n} folders",
        "{n} pastas";
    AppSpaceFolderOne =>
        "1 folder",
        "1 pasta";
    AppSpaceAboutSize =>
        "{name}, about {size}",
        "{name}, cerca de {size}";
    AppSpaceSmall =>
        "Other folders and files",
        "Outras pastas e arquivos";
    AppSpaceStillToRead =>
        "{n} still to read",
        "Faltam {n}";
    AppSpaceStillToReadOne =>
        "1 still to read",
        "Falta 1";

    AppSpacePersonal =>
        "Personal folders not read:",
        "Pastas pessoais não lidas:";
    AppSpacePlaces =>
        "Places that could not be read: {n}",
        "Lugares que não puderam ser lidos: {n}";
    AppSpaceLink =>
        "It is a link, and links are not followed.",
        "É um link, e links não são seguidos.";
}
