//! "Where is my space?": the ring, the list of folders, the scan as it advances and its details.

messages! {
    AppScanning =>
        "Scanning in background mode... {files} files, {size}",
        "Analisando em segundo plano... {files} arquivos, {size}";
    AppScanSummary =>
        "{size} on disk in {files} files and {dirs} folders ({secs} s)",
        "{size} em disco em {files} arquivos e {dirs} pastas ({secs} s)";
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
    AppSpaceHolds =>
        "{name} holds {size}",
        "{name} tem {size}";

    AppSpaceRead =>
        "{size} read in {n} folders.",
        "{size} lidos em {n} pastas.";
    AppSpaceReadOne =>
        "{size} read in 1 folder.",
        "{size} lidos em 1 pasta.";
    AppSpaceNotPersonal =>
        "Your personal folders were not read.",
        "Suas pastas pessoais não foram lidas.";
    AppSpaceReadUntil =>
        "{size} read until then.",
        "{size} lidos até ali.";
    AppSpaceUnread =>
        "{n} could not be read.",
        "{n} não puderam ser lidas.";
    AppSpaceUnreadOne =>
        "1 could not be read.",
        "1 não pôde ser lida.";

    AppSpaceLoose =>
        "Files",
        "Arquivos soltos";
    AppSpaceOther =>
        "Other {n} items",
        "Mais {n} itens";
    AppSpaceSegmentName =>
        "{name}, {size}, {percent}, {i} of {n}",
        "{name}, {size}, {percent}, {i} de {n}";
    AppSpaceHeldName =>
        "Quarantine: {size}, still on the disk",
        "Quarentena: {size}, ainda no disco";
    AppSpaceRingName =>
        "Ring of the folders read. {centre} {under}",
        "Anel das pastas analisadas. {centre} {under}";

    AppSpaceCaption =>
        "Outside, the folders read. Inside, the quarantine.",
        "Por fora, as pastas analisadas. Por dentro, a quarentena.";
    AppSpaceCaptionAlone =>
        "The folders read",
        "As pastas analisadas";
    AppSpaceInside =>
        "Inside {name}",
        "Dentro de {name}";
    AppSpaceFreeOn =>
        "free on {volume}",
        "livres em {volume}";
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
        "{done} of {n} folders ready",
        "{done} de {n} pastas prontas";
    AppSpaceNothingChanges =>
        "Nothing changes on your disk",
        "Nada muda no disco";
    AppSpaceReading =>
        "reading",
        "lendo";
    AppSpaceAboutSize =>
        "{name}, about {size}",
        "{name}, cerca de {size}";
    AppSpaceQueued =>
        "{name}, not read yet",
        "{name}, ainda não lida";
    AppSpaceSmall =>
        "Other folders and files",
        "Outras pastas e arquivos";
    AppSpaceMoreReady =>
        "{n} more ready",
        "Mais {n} prontas";
    AppSpaceMoreToRead =>
        "and {n} more to read",
        "e mais {n} para ler";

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
