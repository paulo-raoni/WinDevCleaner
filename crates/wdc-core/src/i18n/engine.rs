//! Messages the engine produces, apart from the command line's. The app shows some of these too, and
//! a change here changes what the command line prints.

messages! {
    SysStatusAbsent =>
        "not present",
        "não existe";
    SysStatusNeedsAdmin =>
        "only an administrator can read it",
        "só um administrador pode ler";
    SysStatusPartial =>
        "at least {size}; the rest needs an administrator",
        "pelo menos {size}; o resto precisa de um administrador";
    SysHibernationOff =>
        "hibernation is off",
        "a hibernação está desligada";
    SysStatusError =>
        "could not be read",
        "não pôde ser lido";
    SysRecycleBin =>
        "Recycle Bin",
        "Lixeira";
    SysRecycleBinHow =>
        "Empty it from its desktop icon, or let Storage Sense do it (Settings > System > Storage).",
        "Esvazie pelo ícone na área de trabalho, ou deixe o Sensor de Armazenamento fazer isso (Configurações > Sistema > Armazenamento).";
    SysPageFile =>
        "Paging file",
        "Arquivo de paginação";
    SysPageFileHow =>
        "Managed by Windows: Settings > System > About > Advanced system settings > Performance > Advanced > Virtual memory.",
        "Gerenciado pelo Windows: Configurações > Sistema > Sobre > Configurações avançadas do sistema > Desempenho > Avançado > Memória virtual.";
    SysSwapFile =>
        "Swap file (Store apps)",
        "Arquivo de troca (apps da Store)";
    SysSwapFileHow =>
        "Managed by Windows together with the paging file.",
        "Gerenciado pelo Windows junto com o arquivo de paginação.";
    SysHibernation =>
        "Hibernation file",
        "Arquivo de hibernação";
    SysHibernationHow =>
        "`powercfg /h /type reduced` shrinks it; `powercfg /h off` removes it and turns off hibernation and Fast Startup. Both need an administrator terminal.",
        "`powercfg /h /type reduced` diminui o arquivo; `powercfg /h off` remove o arquivo e desliga a hibernação e a Inicialização Rápida. Os dois precisam de um terminal de administrador.";
    SysErrorReports =>
        "Windows error reports",
        "Relatórios de erros do Windows";
    SysErrorReportsHow =>
        "Settings > System > Storage > Temporary files > Windows error reports, or Disk Cleanup.",
        "Configurações > Sistema > Armazenamento > Arquivos temporários > Relatórios de erros do Windows, ou Limpeza de Disco.";
    SysCrashDumps =>
        "App crash dumps",
        "Despejos de falha de apps";
    SysCrashDumpsHow =>
        "Left by apps that crashed. Keep them while you debug a crash; otherwise Disk Cleanup removes them.",
        "Deixados por apps que travaram. Guarde enquanto investiga uma falha; senão a Limpeza de Disco os remove.";
    SysMemoryDumps =>
        "System memory dumps",
        "Despejos de memória do sistema";
    SysLiveKernelReports =>
        "Live kernel reports",
        "Relatórios do kernel em tempo real";
    SysMemoryDumpsHow =>
        "Disk Cleanup > Clean up system files > System error memory dump files (needs an administrator).",
        "Limpeza de Disco > Limpar arquivos do sistema > Arquivos de despejo de memória de erros do sistema (precisa de administrador).";
    SysSystemRestore =>
        "System Restore shadow storage",
        "Armazenamento de sombra da Restauração do Sistema";
    SysSystemRestoreHow =>
        "System Properties > System Protection > Configure. Its size needs an administrator (`vssadmin list shadowstorage`).",
        "Propriedades do Sistema > Proteção do Sistema > Configurar. O tamanho só é visível para administradores (`vssadmin list shadowstorage`).";
    FoundRunning =>
        "running: {names}",
        "em execução: {names}";
    FoundNotRunning =>
        "not running: {names}",
        "não está em execução: {names}";
    FoundNoProcessList =>
        "the list of running programs is not available",
        "a lista de programas em execução não está disponível";
    FoundAge =>
        "last changed {days} days ago (needs {need})",
        "alterado há {days} dias (precisa de {need})";
    FoundNoDate =>
        "its date cannot be read",
        "a data não pôde ser lida";
    FoundListed =>
        "listed in {file}",
        "listado em {file}";
    FoundNotListed =>
        "not listed in {file}",
        "não listado em {file}";
    FoundReferenced =>
        "referenced by {file}",
        "referenciado por {file}";
    FoundNotReferenced =>
        "not referenced by {file}",
        "não referenciado por {file}";
    FoundFileMissing =>
        "{file} not found",
        "{file} não encontrado";
    FoundBadFile =>
        "{file} could not be read",
        "{file} não pôde ser lido";
    FoundVarMissing =>
        "{file}: a variable is not set",
        "{file}: uma variável não está definida";
    FoundNameMatches =>
        "the name matches {pattern}",
        "o nome corresponde a {pattern}";
    FoundNameDiffers =>
        "the name does not match {pattern}",
        "o nome não corresponde a {pattern}";
    FoundDriverOlder =>
        "artifact {a} is older than the installed driver {i}",
        "o artefato {a} é anterior ao driver instalado {i}";
    FoundDriverEqual =>
        "artifact {a} is the installed driver {i}",
        "o artefato {a} é o driver instalado {i}";
    FoundDriverNewer =>
        "artifact {a} is newer than the installed driver {i}: it may be a pending update",
        "o artefato {a} é mais novo que o driver instalado {i}: pode ser uma atualização pendente";
    FoundNoDriver =>
        "no installed NVIDIA driver found",
        "nenhum driver NVIDIA instalado encontrado";
    FoundNoArtifactVersion =>
        "no driver version found in the artifact",
        "nenhuma versão de driver encontrada no artefato";
    FoundUnsupported =>
        "not supported: {what}",
        "não suportado: {what}";
    ForbidVolumeRoot =>
        "the volume root",
        "a raiz do volume";
    ForbidWindows =>
        "Windows",
        "o Windows";
    ForbidProgramFiles =>
        "Program Files: programs are removed only by their own uninstaller",
        "Arquivos de Programas: programas só saem pelo próprio desinstalador";
    ForbidUserProfile =>
        "the user profile itself",
        "a própria pasta do usuário";
    ForbidPersonalFolder =>
        "a personal folder (Documents, Desktop, Pictures, Videos, Music, Downloads)",
        "uma pasta pessoal (Documentos, Área de Trabalho, Imagens, Vídeos, Músicas, Downloads)";
    ForbidOneDrive =>
        "OneDrive",
        "OneDrive";
    ForbidSecrets =>
        "secrets (keys, credentials, SSH, GnuPG)",
        "segredos (chaves, credenciais, SSH, GnuPG)";
    ForbidVirtualDisk =>
        "a virtual disk or mailbox file (VHD, VHDX, PST, OST)",
        "um disco virtual ou arquivo de e-mail (VHD, VHDX, PST, OST)";
    ForbidMessenger =>
        "messenger data",
        "dados de mensageiros";
    ForbidBrowserProfile =>
        "browser profile data (only named cache folders may be touched)",
        "dados de perfil do navegador (só pastas de cache nomeadas podem ser tocadas)";
    ForbidQuarantine =>
        "the quarantine folder",
        "a pasta de quarentena";
    ForbidGit =>
        "a folder with a Git repository",
        "uma pasta com um repositório Git";
    WhyNoRule =>
        "no rule knows this path",
        "nenhuma regra conhece este caminho";
    WhyLocalRule =>
        "only built-in rules can make an item actionable; this is a local rule",
        "só regras embutidas podem tornar um item agível; esta é uma regra local";
    WhyReportOnly =>
        "the rule is report-only",
        "a regra é só de relatório";
    WhyAppManaged =>
        "the app manages it: use its own setting",
        "o app o gerencia: use a configuração dele";
    WhyNeverTouch =>
        "never touched",
        "nunca é tocado";
    WhyCondition =>
        "condition not met: {found}",
        "condição não atendida: {found}";
    WhyMissing =>
        "it does not exist",
        "não existe";
    WhyIsLink =>
        "it is a link: links are never items",
        "é um link: links nunca são itens";
    WhyAllowedRoot =>
        "an allowed root itself is never an item",
        "uma raiz permitida nunca é um item";
    WhyOutsideRoots =>
        "outside the allowed roots",
        "fora das raízes permitidas";
    WhyResolvesOutsideRoots =>
        "resolves through a link to {path}, outside the allowed roots",
        "passa por um link até {path}, fora das raízes permitidas";
    WhyForbidden =>
        "forbidden: {why}",
        "proibido: {why}";
    WhyNotFullyReadable =>
        "its size is incomplete: some of it could not be read",
        "o tamanho está incompleto: parte dele não pôde ser lida";
    WhyNothingToFree =>
        "deleting it would free nothing",
        "apagar não liberaria nada";
    WhyHeldOpen =>
        "held open by: {holders}. Close them and draft again.",
        "mantido aberto por: {holders}. Feche-os e gere o plano de novo.";
    WhyHeldOpenOne =>
        "held open by: {holders}. Close it and draft again.",
        "mantido aberto por: {holders}. Feche-o e gere o plano de novo.";
    ClassRegenerableCache =>
        "regenerable cache",
        "cache regenerável";
    ClassInstallLeftover =>
        "install leftover",
        "sobra de instalação";
    ClassAppManaged =>
        "managed by its app",
        "gerenciado pelo app";
    ClassNeverTouch =>
        "never touch",
        "nunca tocar";
    ActionQuarantine =>
        "can go to quarantine",
        "pode ir para a quarentena";
    ActionReportOnly =>
        "report only",
        "só relatório";
    ActionOpenAppSetting =>
        "use the app's own setting",
        "use a configuração do app";
    ExplainSize =>
        "Size on disk: {size} in {files} files.",
        "Tamanho em disco: {size} em {files} arquivos.";
    ExplainSizeOne =>
        "Size on disk: {size} in 1 file.",
        "Tamanho em disco: {size} em 1 arquivo.";
    ExplainPartial =>
        "Partial: {n} items could not be read, so the real size may be larger.",
        "Parcial: {n} itens não puderam ser lidos, então o tamanho real pode ser maior.";
    ExplainPartialOne =>
        "Partial: 1 item could not be read, so the real size may be larger.",
        "Parcial: 1 item não pôde ser lido, então o tamanho real pode ser maior.";
    ManualCloseApp =>
        "Close the NVIDIA app.",
        "Feche o app NVIDIA.";
    ManualOpenPowerShell =>
        "Open PowerShell as administrator.",
        "Abra o PowerShell como administrador.";
    ManualRunCommand =>
        "Run this command:",
        "Rode este comando:";
    ManualExplainAgain =>
        "Run `wdc explain` on the folder {parent} again to see what is left.",
        "Rode `wdc explain` de novo na pasta {parent} para ver o que sobrou.";
    ManualKeepNewer =>
        "Do not delete this artifact: its driver version {artifact} is newer than the installed driver {installed}, so it may be a pending update.",
        "Não apague este artefato: a versão de driver dele, {artifact}, é mais nova que o driver instalado, {installed}, então pode ser uma atualização pendente.";
    ManualKeepUnknown =>
        "Do not delete this artifact: the versions could not be compared ({why}).",
        "Não apague este artefato: não foi possível comparar as versões ({why}).";
    PlanUnknownFormat =>
        "This plan file has format {format}, which this version does not read. Draft the plan again.",
        "Este arquivo de plano tem formato {format}, que esta versão não lê. Gere o plano de novo.";
    PlanEdited =>
        "This plan was changed after it was written (its hash does not match). Draft it again with `wdc plan`.",
        "Este plano foi alterado depois de escrito (o hash não confere). Gere de novo com `wdc plan`.";
    PlanTooOld =>
        "This plan is {hours} hours old; plans older than 24 hours are refused. Draft it again with `wdc plan`.",
        "Este plano tem {hours} horas; planos com mais de 24 horas são recusados. Gere de novo com `wdc plan`.";
    PlanFromFuture =>
        "This plan is dated in the future. Check the clock and draft it again.",
        "Este plano tem data no futuro. Confira o relógio e gere de novo.";
    PresenceNoDesktop =>
        "No desktop to show the presence code on. Run this in your own Windows session.",
        "Não há área de trabalho para mostrar o código de presença. Rode isto na sua própria sessão do Windows.";
    PresenceCanceled =>
        "Windows Hello was cancelled. Nothing was changed.",
        "O Windows Hello foi cancelado. Nada foi alterado.";
    PresenceWrongCode =>
        "Wrong code. Nothing was changed.",
        "Código errado. Nada foi alterado.";
    PresenceTimedOut =>
        "No code was typed in time. Nothing was changed.",
        "Nenhum código foi digitado a tempo. Nada foi alterado.";
    PresenceNoInput =>
        "The console input ended without a code. Nothing was changed.",
        "A entrada do console terminou sem um código. Nada foi alterado.";
    PresenceHelloFailed =>
        "Windows Hello did not verify you ({detail}). Nothing was changed.",
        "O Windows Hello não confirmou você ({detail}). Nada foi alterado.";
    PresenceUnsupported =>
        "Presence cannot be proven on this system. Nothing was changed.",
        "Não é possível provar presença neste sistema. Nada foi alterado.";
    PresenceHelloPrompt =>
        "Confirm with Windows Hello (PIN, face or fingerprint)...",
        "Confirme com o Windows Hello (PIN, rosto ou digital)...";
    PresenceDialogText =>
        "WinDevCleaner needs to know a person is here.\n\nType this code in the console where you ran the command:\n\n{code}\n\nIf you did not run a WinDevCleaner command, close this and type nothing.",
        "O WinDevCleaner precisa saber que há uma pessoa aqui.\n\nDigite este código no console onde você rodou o comando:\n\n{code}\n\nSe você não rodou um comando do WinDevCleaner, feche isto e não digite nada.";
    PresenceTypeCode =>
        "A code is shown in a desktop dialog (never here). Type it and press Enter:",
        "Um código aparece numa janela da área de trabalho (nunca aqui). Digite e tecle Enter:";
    PurgeTooRecent =>
        "kept in quarantine for {days} more days (early purge is only for caches and install leftovers)",
        "fica na quarentena por mais {days} dias (apagar antes só vale para caches e sobras de instalação)";
    PurgeNotCache =>
        "early purge is only for regenerable caches and install leftovers; rule {rule} is neither",
        "apagar antes do prazo só vale para caches regeneráveis e sobras de instalação; a regra {rule} não é nenhum dos dois";
    PurgeNotExplained =>
        "its explanation was not shown when it was approved, so it waits the 7 days",
        "a explicação não foi mostrada na aprovação, então espera os 7 dias";
    PurgeOutside =>
        "the stored path {path} is not inside a quarantine folder; nothing deleted",
        "o caminho guardado {path} não está numa pasta de quarentena; nada apagado";
    PurgeChanged =>
        "what is in quarantine is not what was moved there; nothing done",
        "o que está na quarentena não é o que foi movido para lá; nada feito";
    PurgeFailed =>
        "could not delete: {error}",
        "não foi possível apagar: {error}";
    RestoreUnknown =>
        "No quarantined item has this id. `wdc quarantine` lists them.",
        "Nenhum item da quarentena tem este id. `wdc quarantine` lista os itens.";
    RestoreExists =>
        "{original} exists again (the app recreated it?). Both are kept: the quarantined copy stays at {stored}. Remove or rename one, then restore.",
        "{original} existe de novo (o app recriou?). Os dois foram mantidos: a cópia da quarentena continua em {stored}. Remova ou renomeie um, e restaure.";
    RestoreParentChanged =>
        "The folder it was in, {path}, is gone or is now a link. Nothing was moved.",
        "A pasta onde estava, {path}, sumiu ou agora é um link. Nada foi movido.";
    RestoreNotAllowed =>
        "Its original place is not one WinDevCleaner may act on now. Nothing was moved.",
        "O lugar original não é um onde o WinDevCleaner possa agir agora. Nada foi movido.";
    RestoreMissing =>
        "The quarantined copy is gone.",
        "A cópia da quarentena sumiu.";
    ApplyRenameFailed =>
        "could not move it ({error}); nothing forced",
        "não foi possível mover ({error}); nada foi forçado";
    ApplyOpenFailed =>
        "could not open it ({error}); nothing forced",
        "não foi possível abri-lo ({error}); nada foi forçado";
    ApplyHeldOpen =>
        "held open by {holders}; close it and run again",
        "mantido aberto por {holders}; feche-o e rode de novo";
    ApplyHeldOpenMany =>
        "held open by {holders}; close them and run again",
        "mantido aberto por {holders}; feche-os e rode de novo";
    ApplyNotAllowed =>
        "its real path {path} is not allowed: {why}",
        "o caminho real {path} não é permitido: {why}";
    ApplyChanged =>
        "it changed since the plan ({what}); draft the plan again",
        "mudou desde o plano ({what}); gere o plano de novo";
    ApplyNoMatch =>
        "no built-in rule matches {path} as an item now",
        "nenhuma regra embutida reconhece {path} como item agora";
    ApplyRuleChanged =>
        "another rule matches it now ({rule}); draft the plan again",
        "outra regra o reconhece agora ({rule}); gere o plano de novo";
    ApplyQuarantineUnsafe =>
        "the quarantine folder is not safe to use ({detail})",
        "a pasta de quarentena não é segura para usar ({detail})";
    ProgSizeNote =>
        "Sizes are what each installer reports (EstimatedSize in the registry), not a measured size.",
        "Os tamanhos são os que cada instalador informa (EstimatedSize no registro), não um tamanho medido.";
    ProgReadOnlyNote =>
        "Read-only: WinDevCleaner never runs an uninstall command and changes nothing. The commands are for the person to run.",
        "Só leitura: o WinDevCleaner nunca executa um comando de desinstalação e não altera nada. Os comandos são para a pessoa executar.";
    ProgWhyName =>
        "Named exactly like the program {program}, which is no longer installed.",
        "Tem exatamente o nome do programa {program}, que não está mais instalado.";
    ProgWhyPublisher =>
        "Named exactly like the publisher {publisher} of {program}, which is no longer installed, and no installed program has that publisher.",
        "Tem exatamente o nome do fabricante {publisher} de {program}, que não está mais instalado, e nenhum programa instalado é desse fabricante.";
    CliProgramsFirstLook =>
        "This is the first look: the list was saved. Run it again after an uninstall to see what the program left behind.",
        "Esta é a primeira consulta: a lista foi salva. Rode de novo depois de uma desinstalação para ver o que o programa deixou.";
    ProgKeysUnreadable =>
        "{n} uninstall key(s) could not be read, so folders left behind were not checked this time.",
        "{n} chave(s) de desinstalação não puderam ser lidas, então as pastas deixadas para trás não foram verificadas desta vez.";
}
