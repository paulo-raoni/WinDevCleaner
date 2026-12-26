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
        "WinDevCleaner only shows these items. It never changes them.",
        "O WinDevCleaner só mostra estes itens. Nunca mexe neles.";
    AppSystemCanFreeTitle =>
        "{size} you can free in Windows",
        "{size} que você pode liberar no Windows";
    AppSystemNothingTitle =>
        "Nothing measured to free in Windows",
        "Nada medido para liberar no Windows";
    AppSystemLead =>
        "WinDevCleaner only shows. Open an item to see how to do it.",
        "O WinDevCleaner só mostra. Abra um item para ver como fazer.";
    AppSystemCanBeFreed =>
        "Can be freed",
        "Dá para liberar";
    AppSystemWindowsNeeds =>
        "Windows needs them",
        "O Windows precisa deles";
    AppSystemAdminOnly =>
        "Only an administrator sees",
        "Só um administrador vê";
    AppNotMeasured =>
        "not measured",
        "não medido";
    AppAtLeast =>
        "at least {size}",
        "pelo menos {size}";
    AppSystemBar =>
        "You can free {free}. Windows needs {needs}.",
        "Dá para liberar {free}. O Windows precisa de {needs}.";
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
    AppItemPageFile =>
        "Paging file",
        "Arquivo de paginação";
    AppItemSwapFile =>
        "Swap file",
        "Arquivo de troca";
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
    AppLinePageFile =>
        "Extra memory for when the RAM fills up",
        "Memória extra para quando a RAM enche";
    AppLineSwapFile =>
        "Used by Store apps",
        "Usado pelos apps da Store";
    AppLineHibernation =>
        "For hibernation and Fast Startup",
        "Para a hibernação e a Inicialização Rápida";
    AppLineHibernationOff =>
        "Hibernation is off on this PC",
        "A hibernação está desligada neste PC";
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
        "Open Temporary files. In some versions it is under Cleanup recommendations.",
        "Abra Arquivos temporários. Em algumas versões fica em Recomendações de limpeza.";
    AppHowReports3 =>
        "Leave only the Windows error reports entry selected and remove it.",
        "Deixe marcada só a entrada de relatórios de erros do Windows e remova.";
    AppHowCrashKeep =>
        "Keep them while you investigate a crash.",
        "Guarde enquanto investiga uma falha.";
    AppHowCrash1 =>
        "If you are not investigating one, open the folder below in File Explorer.",
        "Se não estiver investigando, abra a pasta abaixo no Explorador de Arquivos.";
    AppHowCrash2 =>
        "Delete the files in it.",
        "Apague os arquivos dela.";
    AppHowCleanup =>
        "Open Disk Cleanup and choose Clean up system files. It needs an administrator.",
        "Abra a Limpeza de Disco e escolha Limpar arquivos do sistema. Precisa de administrador.";
    AppHowDumps =>
        "Select the entries for system error memory dumps and minidumps, and confirm.",
        "Marque as entradas de despejos de memória e de minidespejos de erros do sistema e confirme.";
    AppHowKernel =>
        "If an entry for memory dumps is listed, select it and confirm. It may not cover these reports.",
        "Se houver uma entrada de despejos de memória, marque e confirme. Ela pode não incluir estes relatórios.";
    AppHowPageFile =>
        "Windows usually manages its size: there is nothing to do.",
        "O Windows costuma cuidar do tamanho: não há nada a fazer.";
    AppHowSwapFile =>
        "Windows manages it together with the paging file.",
        "O Windows cuida dele junto com o arquivo de paginação.";
    AppHowHibernation =>
        "You can make it smaller or turn it off, in an administrator terminal. WinDevCleaner never runs these commands.",
        "Dá para diminuir ou desligar, num terminal de administrador. O WinDevCleaner nunca executa estes comandos.";
    AppHowHibernationReduced =>
        "Smaller file. Fast Startup still works, hibernation does not.",
        "Arquivo menor. A Inicialização Rápida continua, a hibernação não.";
    AppHowHibernationOff =>
        "Removes the file. Turns off hibernation and Fast Startup.",
        "Remove o arquivo. Desliga a hibernação e a Inicialização Rápida.";
    AppHowHibernationOn =>
        "Undoes `powercfg /h off`.",
        "Desfaz o `powercfg /h off`.";
    AppNothingToDo =>
        "Nothing to do.",
        "Nada a fazer.";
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
        "WinDevCleaner runs without administrator rights, so it cannot measure this.",
        "O WinDevCleaner roda sem permissão de administrador, então não consegue medir isto.";
    AppWhyUnread =>
        "It could not be read.",
        "Não foi possível ler.";
    AppMoreAdmin =>
        "The + means there is more, which only an administrator can see.",
        "O + indica que há mais, que só um administrador pode ver.";
    AppMoreUnread =>
        "The + means that part of it could not be read.",
        "O + indica que uma parte não pôde ser lida.";
    AppWhereItIs =>
        "Where it is",
        "Onde fica";
}
