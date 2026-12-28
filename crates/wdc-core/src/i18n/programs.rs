//! Programs screen of the app.

messages! {
    AppProgramsQuietLabel =>
        "To uninstall without questions:",
        "Para desinstalar sem perguntas:";
    AppReadPrograms =>
        "Read installed programs",
        "Ler programas instalados";
    AppProgramsNotRead =>
        "Installed programs have not been read yet. This is read-only: the app never runs an uninstall command.",
        "Os programas instalados ainda não foram lidos. É só leitura: o app nunca executa um comando de desinstalação.";
    AppProgramsCountOne =>
        "1 installed program.",
        "1 programa instalado.";
    AppProgramsCount =>
        "{n} installed programs.",
        "{n} programas instalados.";
    AppProgramsIntro =>
        "Each size is what the installer reports, not a measured one. The app never runs an uninstall command: select one to copy it, and run it yourself if you want to.",
        "Cada tamanho é o que o instalador informa, não um tamanho medido. O app nunca executa um comando de desinstalação: selecione um para copiar e execute você mesmo, se quiser.";
    AppProgramsNone =>
        "Windows lists no installed program.",
        "O Windows não lista nenhum programa instalado.";
    AppProgramsNoSize =>
        "no size",
        "sem tamanho";
    AppProgramsInstalled =>
        "installed {date}",
        "instalado em {date}";
    AppProgramsThisUser =>
        "for you only",
        "só para você";
    AppProgramsAllUsers =>
        "for all users",
        "para todos os usuários";
    AppProgramsUninstallLabel =>
        "To uninstall:",
        "Para desinstalar:";
    AppProgramsNoCommand =>
        "Windows has no uninstall command for it.",
        "O Windows não tem um comando de desinstalação para ele.";
    AppProgramsReadError =>
        "Something could not be read or saved: {error}.",
        "Não foi possível ler ou salvar algo: {error}.";
    AppProgramsUnreadableOne =>
        "1 uninstall key could not be read, so folders left behind were not checked this time.",
        "1 chave de desinstalação não pôde ser lida, então as pastas deixadas para trás não foram verificadas desta vez.";
    AppProgramsUnreadable =>
        "{n} uninstall keys could not be read, so folders left behind were not checked this time.",
        "{n} chaves de desinstalação não puderam ser lidas, então as pastas deixadas para trás não foram verificadas desta vez.";
    AppProgramsFirstLook =>
        "This is the first look, so the list was saved. Read the programs again after an uninstall to see what it left behind.",
        "Esta é a primeira consulta, então a lista foi salva. Leia os programas de novo depois de uma desinstalação para ver o que ficou para trás.";
    AppProgramsLeftovers =>
        "Folders left behind by programs uninstalled since the last look",
        "Pastas deixadas por programas desinstalados desde a última consulta";
    AppProgramsNoLeftovers =>
        "No program uninstalled since the last look left a folder named exactly like it or its publisher.",
        "Nenhum programa desinstalado desde a última consulta deixou uma pasta com exatamente o nome dele ou do fabricante.";
    AppProgramsCandidate =>
        "Only a candidate. Check it yourself before doing anything: the app never removes it.",
        "É só uma candidata. Confira antes de fazer qualquer coisa: o app nunca a remove.";
}
