//! System items screen of the app.

messages! {
    AppReadSystem =>
        "Read system items",
        "Ler itens do sistema";
    AppReadAgain =>
        "Read again",
        "Ler de novo";
    AppReading =>
        "Reading…",
        "Lendo…";
    AppSystemQuestion =>
        "What does Windows itself keep on this PC?",
        "O que o próprio Windows guarda neste PC?";
    AppSystemNeverChanges =>
        "WinDevCleaner only shows these items, never changes them.",
        "O WinDevCleaner só mostra estes itens, nunca mexe neles.";
    AppSystemCanFreeTitle =>
        "You can free {size}",
        "Dá para liberar {size}";
    AppSystemNothingTitle =>
        "Nothing measured to free in Windows",
        "Nada medido para liberar no Windows";
    AppSystemNothingAtAll =>
        "Nothing to free in Windows",
        "Nada para liberar no Windows";
    AppSystemLead =>
        "You do it yourself, in Windows: open an item to see how.",
        "Quem faz é você, no Windows: abra um item para ver como.";
    AppSystemCanBeFreed =>
        "Can be freed",
        "Dá para liberar";
    AppSystemWindowsUses =>
        "Windows uses",
        "O Windows usa";
    AppSystemAdminOnly =>
        "Only an administrator sees",
        "Só um administrador vê";
    AppSystemEmpty =>
        "Empty: {names}.",
        "Sem nada: {names}.";
    AppSystemHibernationOff =>
        "Hibernation is off.",
        "A hibernação está desligada.";
    AppNotMeasured =>
        "not measured",
        "não medido";
    AppAtLeast =>
        "at least {size}",
        "pelo menos {size}";
    AppSystemBar =>
        "You can free {free}. Windows uses {needs}.",
        "Dá para liberar {free}. O Windows usa {needs}.";
    AppItemRecycleBin =>
        "Recycle Bin",
        "Lixeira";
    AppItemErrorReports =>
        "Windows error reports",
        "Relatórios de erros do Windows";
    AppItemCrashDumps =>
        "App crash dumps",
        "Despejos de falha de apps";
    AppItemMemoryDumps =>
        "System memory dumps",
        "Despejos de memória do sistema";
    AppItemKernelReports =>
        "Kernel reports",
        "Relatórios do kernel";
    AppItemVirtualMemory =>
        "Virtual memory",
        "Memória virtual";
    AppItemHibernation =>
        "Hibernation",
        "Hibernação";
    AppItemRestorePoints =>
        "Restore points",
        "Pontos de restauração";
    AppLineRecycleBin =>
        "Files you already threw away",
        "Arquivos que você já jogou fora";
    AppLineErrorReports =>
        "Old records of programs that failed",
        "Registros antigos de programas que falharam";
    AppLineCrashDumps =>
        "Memory copies of apps that crashed",
        "Cópias da memória de apps que travaram";
    AppLineMemoryDumps =>
        "Memory copies of when Windows crashed",
        "Cópias da memória de quando o Windows travou";
    AppLineKernelReports =>
        "Reports of failures in Windows and its drivers",
        "Relatórios de falhas do Windows e dos drivers";
    AppLineVirtualMemory =>
        "Extends the RAM",
        "Complementa a RAM";
    AppLineHibernation =>
        "For hibernation and Fast Startup",
        "Para a hibernação e a Inicialização Rápida";
    AppLineRestorePoints =>
        "Let you take Windows back to an earlier day",
        "Permitem voltar o Windows a um dia anterior";
    AppHowRecycleBin1 =>
        "Open the Recycle Bin and check what is in it.",
        "Abra a Lixeira e confira o que há nela.";
    AppHowRecycleBin2 =>
        "Right-click its icon on the desktop.",
        "Clique com o botão direito no ícone dela, na área de trabalho.";
    AppHowRecycleBin3 =>
        "Choose Empty Recycle Bin.",
        "Escolha Esvaziar Lixeira.";
    AppHowReports1 =>
        "Open Settings, System, Storage.",
        "Abra Configurações, Sistema, Armazenamento.";
    AppHowReports2 =>
        "Open Temporary files (in some versions, under Cleanup recommendations).",
        "Abra Arquivos temporários (em algumas versões, em Recomendações de limpeza).";
    AppHowReports3 =>
        "Leave only the Windows error reports entry selected and remove it.",
        "Deixe marcada só a entrada de relatórios de erros do Windows e remova.";
    AppHowCrash1 =>
        "If you are not investigating a crash, open the folder below in File Explorer.",
        "Se não estiver investigando uma falha, abra a pasta abaixo no Explorador de Arquivos.";
    AppHowCrash2 =>
        "Delete the files in it.",
        "Apague os arquivos dela.";
    AppHowCleanup =>
        "Open Disk Cleanup and choose Clean up system files.",
        "Abra a Limpeza de Disco e escolha Limpar arquivos do sistema.";
    AppHowCleanupAdmin =>
        "Cleaning it needs an administrator.",
        "Limpar precisa de administrador.";
    AppHowDumps =>
        "Select the entries for system error memory dumps and minidumps, and confirm.",
        "Marque as entradas de despejos de memória e de minidespejos de erros do sistema e confirme.";
    AppHowKernel =>
        "If memory dumps are listed, select them and confirm; they may not include these reports.",
        "Se houver despejos de memória na lista, marque e confirme; eles podem não incluir estes relatórios.";
    AppHowVirtualMemory =>
        "Windows usually takes care of its size.",
        "O Windows costuma cuidar do tamanho dela.";
    AppHowHibernation =>
        "WinDevCleaner never runs these commands: use an administrator terminal.",
        "O WinDevCleaner nunca executa estes comandos: use um terminal de administrador.";
    AppHowHibernationNeverRuns =>
        "WinDevCleaner never runs these commands.",
        "O WinDevCleaner nunca executa estes comandos.";
    AppHowHibernationReduced =>
        "Smaller file: Fast Startup still works, hibernation does not.",
        "Arquivo menor: a Inicialização Rápida continua, a hibernação não.";
    AppHowHibernationOff =>
        "Removes the file and turns off hibernation and Fast Startup.",
        "Remove o arquivo e desliga a hibernação e a Inicialização Rápida.";
    AppHowHibernationOn =>
        "Undoes `powercfg /h off`.",
        "Desfaz o `powercfg /h off`.";
    AppHowRestore1 =>
        "Open System Properties, System Protection.",
        "Abra Propriedades do Sistema, Proteção do Sistema.";
    AppHowRestore2 =>
        "Choose the drive and press Configure to change the space it may use.",
        "Escolha a unidade e aperte Configurar para mudar o espaço que ela pode usar.";
    AppHowRestoreSize =>
        "Shows the size, in an administrator terminal.",
        "Mostra o tamanho, num terminal de administrador.";
    AppWhyAdmin =>
        "Only an administrator can measure it.",
        "Só um administrador consegue medir.";
    AppWhyAdminCleanup =>
        "Measuring and cleaning it need an administrator.",
        "Medir e limpar precisam de administrador.";
    AppWhyAdminHibernation =>
        "Measuring and changing it need an administrator.",
        "Medir e mudar precisam de administrador.";
    AppWhyAdminRestore =>
        "Only an administrator terminal shows its size:",
        "Só um terminal de administrador mostra o tamanho:";
    AppWhyUnread =>
        "It could not be read.",
        "Não foi possível ler.";
    AppMoreAdmin =>
        "The + is more, which only an administrator can see.",
        "O + é o que só um administrador consegue ver.";
    AppMoreAdminCleanup =>
        "The + is more, which only an administrator can see or clean.",
        "O + é o que só um administrador consegue ver ou limpar.";
    AppMoreUnread =>
        "The + means part of it could not be read.",
        "O + indica que uma parte não pôde ser lida.";
}
