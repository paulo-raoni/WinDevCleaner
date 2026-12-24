//! Messages of the command line. The app shows some of these too, so a change here changes both.

messages! {
    CliUsage =>
        "WinDevCleaner {version}: find where your disk space is, and clean it safely.\n\nUsage:\n  wdc scan [PATH ...] [--json] [--throttle MS] [--top N] [--depth N] [--jobs N] [--lang en|pt-BR]\n      Gentle scan (background mode) of the read scope, or of the given folders.\n      --top N shows the N largest folders and the N largest files (default 20 and 10) and keeps N files in\n      the JSON list `top_files` (default 50); the JSON `largest_dirs` is cut by --depth, not by --top.\n      --jobs N (1 to 4, default 1) walks with N threads, each in background mode: the same\n      report, faster on a cold disk, when you are waiting for it.\n      Saves a snapshot in the WinDevCleaner data folder; changes nothing else.\n  wdc explain PATH [--json]\n      Why a folder or file is here, the rule that knows it, and what deleting it would free.\n  wdc diff [--from SNAPSHOT] [--to SNAPSHOT] [--min-mb N] [--limit N] [--json]\n      What grew since the previous scan of the same folders (from the saved snapshots).\n  wdc plan [PATH ...] [--class CLASS] [--rule ID] [-o FILE] [--json]\n      Drafts a plan of what may move to quarantine now, each item explained. Changes nothing.\n  wdc plan show FILE [--json]\n  wdc apply --plan FILE [--purge-now] [--json]\n      Moves the plan's items to quarantine after re-checking each one. Needs proof that\n      you are here (Windows Hello, or a code shown in a desktop dialog).\n  wdc quarantine [--json]\n  wdc restore ID\n  wdc purge [--now] [ID ...]\n      Deletes quarantined items older than 7 days; --now also younger caches and install\n      leftovers. Restore and purge need the same proof.\n  wdc programs [--json]\n      Installed programs with the size each installer reports and its own uninstall command\n      (never run by this tool), then the folders left behind by programs uninstalled since the\n      last look. Read-only.\n  wdc mcp [--show]\n      MCP server on stdio for AI agents. Drives the WinDevCleaner app when it is open\n      (--show opens it); otherwise runs headless. Agents can never apply by themselves.\n  wdc --version\n",
        "WinDevCleaner {version}: descubra onde está o espaço do seu disco, e limpe com segurança.\n\nUso:\n  wdc scan [PASTA ...] [--json] [--throttle MS] [--top N] [--depth N] [--jobs N] [--lang en|pt-BR]\n      Análise suave (modo em segundo plano) do escopo de leitura, ou das pastas indicadas.\n      --top N mostra as N maiores pastas e os N maiores arquivos (padrão 20 e 10) e guarda N arquivos na\n      lista JSON `top_files` (padrão 50); `largest_dirs` no JSON é cortada por --depth, não por --top.\n      --jobs N (1 a 4, padrão 1) percorre com N threads, cada uma em modo em segundo plano: o\n      mesmo relatório, mais rápido num disco frio, quando você está esperando por ele.\n      Salva um snapshot na pasta de dados do WinDevCleaner; não altera mais nada.\n  wdc explain CAMINHO [--json]\n      Por que uma pasta ou arquivo está aqui, a regra que o conhece, e o que apagar liberaria.\n  wdc diff [--from SNAPSHOT] [--to SNAPSHOT] [--min-mb N] [--limit N] [--json]\n      O que cresceu desde a análise anterior das mesmas pastas (pelos snapshots salvos).\n  wdc plan [CAMINHO ...] [--class CLASSE] [--rule ID] [-o ARQUIVO] [--json]\n      Monta um plano do que pode ir para a quarentena agora, cada item explicado. Não altera nada.\n  wdc plan show ARQUIVO [--json]\n  wdc apply --plan ARQUIVO [--purge-now] [--json]\n      Move os itens do plano para a quarentena depois de checar cada um de novo. Precisa de\n      prova de que você está aqui (Windows Hello, ou um código numa janela da área de trabalho).\n  wdc quarantine [--json]\n  wdc restore ID\n  wdc purge [--now] [ID ...]\n      Apaga itens da quarentena com mais de 7 dias; --now também caches e sobras de instalação\n      mais novos. Restaurar e apagar precisam da mesma prova.\n  wdc programs [--json]\n      Programas instalados com o tamanho que cada instalador informa e o seu comando de\n      desinstalação (nunca executado por esta ferramenta), e as pastas deixadas por programas\n      desinstalados desde a última consulta. Só leitura.\n  wdc mcp [--show]\n      Servidor MCP em stdio para agentes de IA. Comanda o app WinDevCleaner quando ele\n      está aberto (--show abre o app); senão roda sem janela. Agentes nunca aplicam sozinhos.\n  wdc --version\n";
    CliUnknownCommand =>
        "Unknown command or option: {arg}. Run `wdc --help`.",
        "Comando ou opção desconhecida: {arg}. Rode `wdc --help`.";
    CliBadValue =>
        "Invalid value for {option}: {value}.",
        "Valor inválido para {option}: {value}.";
    CliJobsRange =>
        "--jobs takes a whole number from 1 to 4 (got: {value}).",
        "--jobs aceita um número inteiro de 1 a 4 (recebido: {value}).";
    CliScanStarting =>
        "Scanning {roots} in background mode...",
        "Analisando {roots} em modo de segundo plano...";
    CliScanDone =>
        "Scanned {files} files in {dirs} folders in {secs} s.",
        "Analisados {files} arquivos em {dirs} pastas em {secs} s.";
    CliSizeOnDisk =>
        "Size on disk: {size}",
        "Tamanho em disco: {size}";
    CliLargestFolders =>
        "Largest folders:",
        "Maiores pastas:";
    CliLargestFiles =>
        "Largest files:",
        "Maiores arquivos:";
    CliHardLinkNote =>
        "({links} names, counted once)",
        "({links} nomes, contado uma vez)";
    CliLinks =>
        "{n} links (junctions, symbolic links, mount points) recorded and not followed.",
        "{n} links (junções, links simbólicos, pontos de montagem) registrados e não seguidos.";
    CliHardLinkDupes =>
        "{n} extra names of hard-linked files were counted once, not twice.",
        "{n} nomes extras de arquivos com hard link foram contados uma vez, não duas.";
    CliPlaceholders =>
        "{n} cloud files not stored on this disk counted as 0 and never downloaded.",
        "{n} arquivos de nuvem que não estão neste disco contados como 0 e nunca baixados.";
    CliExcluded =>
        "{n} personal folders skipped (Documents, Desktop, Pictures, Videos, Music, Downloads, OneDrive).",
        "{n} pastas pessoais ignoradas (Documentos, Área de Trabalho, Imagens, Vídeos, Músicas, Downloads, OneDrive).";
    CliErrors =>
        "{n} items could not be read (access denied or gone); `--json` lists them.",
        "{n} itens não puderam ser lidos (acesso negado ou removidos); `--json` lista quais.";
    CliSnapshotSaved =>
        "Snapshot saved: {path} ({kept} kept, {size} in total).",
        "Snapshot salvo: {path} ({kept} guardados, {size} no total).";
    CliSnapshotFailed =>
        "Could not save the snapshot: {error}",
        "Não foi possível salvar o snapshot: {error}";
    CliScanFailed =>
        "Scan failed: {error}",
        "A análise falhou: {error}";
    CliCancelled =>
        "Scan cancelled.",
        "Análise cancelada.";
    CliDiffHeader =>
        "What changed between the scans of {from} and {to}: {delta} in total.",
        "O que mudou entre as análises de {from} e {to}: {delta} no total.";
    CliDiffNone =>
        "No folder changed by {min} or more.",
        "Nenhuma pasta mudou {min} ou mais.";
    CliDiffNeedTwo =>
        "Comparing needs two scans of the same folders. Run `wdc scan` again later.",
        "Para comparar são precisas duas análises das mesmas pastas. Rode `wdc scan` de novo mais tarde.";
    CliDiffFiles =>
        "Large files, new or grown:",
        "Arquivos grandes, novos ou que cresceram:";
    CliDiffMore =>
        "... and {n} more changes (see --limit).",
        "... e mais {n} mudanças (veja --limit).";
    CliPlanLeftOutMore =>
        "... and {n} more left out (`--json` lists them all).",
        "... e mais {n} deixados de fora (`--json` lista todos).";
    DiffNew =>
        "new",
        "novo";
    DiffGrown =>
        "grew",
        "cresceu";
    DiffShrunk =>
        "shrank",
        "diminuiu";
    DiffRemoved =>
        "removed",
        "removido";
    CliSystemItems =>
        "System items (report-only; Windows manages them):",
        "Itens do sistema (só relatório; o Windows os gerencia):";
    KindFolder =>
        "folder",
        "pasta";
    KindFile =>
        "file",
        "arquivo";
    KindMissing =>
        "does not exist",
        "não existe";
    KindLink =>
        "link",
        "link";
    ExplainItem =>
        "{item} ({kind})",
        "{item} ({kind})";
    ExplainInside =>
        "{path} is inside this item.",
        "{path} está dentro deste item.";
    ExplainFreed =>
        "Deleting it would free: {size}.",
        "Apagar liberaria: {size}.";
    ExplainLinked =>
        "{size} has {n} names; while one is outside this item, deleting it frees nothing of that file:",
        "{size} tem {n} nomes; enquanto um estiver fora deste item, apagar não libera nada desse arquivo:";
    ExplainOutside =>
        "(outside this item)",
        "(fora deste item)";
    ExplainRule =>
        "Rule: {title} ({class}; {action}).",
        "Regra: {title} ({class}; {action}).";
    ExplainLocalRuleNote =>
        "Local rule from {file}: always report-only.",
        "Regra local de {file}: sempre só relatório.";
    ExplainUnknown =>
        "No rule knows this path. It is reported, never actionable; an agent can investigate it and propose a rule with its evidence.",
        "Nenhuma regra conhece este caminho. Ele é relatado, nunca agido; um agente pode investigar e propor uma regra com a evidência.";
    ExplainEvidence =>
        "Why it is here: {text}",
        "Por que está aqui: {text}";
    ExplainSource =>
        "Source: {text}",
        "Fonte: {text}";
    ExplainCost =>
        "Cost of removing it: {text}",
        "Custo de remover: {text}";
    ExplainHow =>
        "How to manage it: {text}",
        "Como gerenciar: {text}";
    ExplainManualHeader =>
        "Manual steps (this tool never deletes it):",
        "Passos manuais (esta ferramenta nunca apaga isto):";
    ExplainConditions =>
        "Conditions:",
        "Condições:";
    ExplainActionable =>
        "Actionable: yes. `wdc plan` can include it; nothing is changed now.",
        "Pode ser agido: sim. O `wdc plan` pode incluí-lo; nada é alterado agora.";
    ExplainNotActionable =>
        "Actionable: no.",
        "Pode ser agido: não.";
    ExplainScope =>
        "Allowed root: {root}",
        "Raiz permitida: {root}";
    CliUnknownLarge =>
        "Large folders no rule knows (an agent can investigate them and propose a rule):",
        "Pastas grandes que nenhuma regra conhece (um agente pode investigar e propor uma regra):";
    DiffUnknownTag =>
        "no rule knows it",
        "nenhuma regra conhece";
    CliPlanHeader =>
        "Plan {hash} ({at}): {n} items, {size} on disk, {freed} freed once purged.",
        "Plano {hash} ({at}): {n} itens, {size} em disco, {freed} liberados depois de apagados.";
    CliPlanFrees =>
        "frees {size}",
        "libera {size}";
    CliPlanEmpty =>
        "Nothing is eligible now.",
        "Nada pode ser movido agora.";
    CliPlanNotIncluded =>
        "Not included:",
        "Fora do plano:";
    CliPlanSaved =>
        "Plan saved: {path}",
        "Plano salvo: {path}";
    CliPlanNext =>
        "Review it with `wdc plan show {path}`, then apply it yourself with `wdc apply --plan {path}`.",
        "Revise com `wdc plan show {path}` e aplique você mesmo com `wdc apply --plan {path}`.";
    CliRefused =>
        "Refused: {why}",
        "Recusado: {why}";
    CliFreeSpace =>
        "Free space on {volume}: {before} before, {after} after ({measured}; expected {expected}).",
        "Espaço livre em {volume}: {before} antes, {after} depois ({measured}; esperado {expected}).";
    CliFreeSpaceMoved =>
        "Free space on {volume}: {before} before, {after} after ({measured}). The items are in quarantine, not deleted: the space returns when they are purged ({expected} expected).",
        "Espaço livre em {volume}: {before} antes, {after} depois ({measured}). Os itens estão na quarentena, não foram apagados: o espaço volta quando forem apagados ({expected} esperados).";
    CliApplyAsk =>
        "These items move to quarantine (nothing is deleted; `wdc restore` puts them back). This needs proof that you are here.",
        "Estes itens vão para a quarentena (nada é apagado; `wdc restore` devolve). Isto precisa de prova de que você está aqui.";
    CliApplyAskPurge =>
        "These items move to quarantine and caches and install leftovers are deleted right away. This needs proof that you are here.",
        "Estes itens vão para a quarentena e caches e sobras de instalação são apagados na hora. Isto precisa de prova de que você está aqui.";
    CliApplyWhat =>
        "Move {n} items ({size}) of WinDevCleaner plan {hash} to quarantine",
        "Mover {n} itens ({size}) do plano {hash} do WinDevCleaner para a quarentena";
    CliApplyMoved =>
        "Moved {n} items ({size}) to quarantine.",
        "{n} itens ({size}) movidos para a quarentena.";
    CliSkipped =>
        "skipped {path}: {why}",
        "ignorado {path}: {why}";
    CliApplyNext =>
        "Quarantine frees nothing yet: `wdc purge` deletes items after 7 days ({size} expected), `wdc restore ID` puts one back.",
        "A quarentena ainda não libera nada: `wdc purge` apaga os itens depois de 7 dias ({size} esperados), `wdc restore ID` devolve um.";
    CliPurged =>
        "Deleted {n} items ({size}) for good.",
        "{n} itens ({size}) apagados de vez.";
    CliQuarantineEmpty =>
        "Quarantine is empty.",
        "A quarentena está vazia.";
    CliQuarantineHeld =>
        "Quarantine holds {size} in {n} items (it frees nothing until purged).",
        "A quarentena guarda {size} em {n} itens (não libera nada até ser apagada).";
    CliQuarantineLine =>
        "{rule}, {days} days ago, at {stored}",
        "{rule}, há {days} dias, em {stored}";
    CliRestoreWhat =>
        "Put {stored} back at {original}",
        "Devolver {stored} para {original}";
    CliRestored =>
        "Restored {path}.",
        "{path} restaurado.";
    CliPurgeWhat =>
        "Delete quarantined items for good (up to {size})",
        "Apagar de vez itens da quarentena (até {size})";
    ProgLeftoverNote =>
        "Candidate only (install leftover): a person must confirm it before anything is done. Run {explain} to see what it is. The tool never removes it.",
        "Apenas candidata (sobra de instalação): uma pessoa precisa confirmar antes de qualquer ação. Rode {explain} para ver o que é. A ferramenta nunca a remove.";
    ProgScopeUser =>
        "this user",
        "este usuário";
    ProgScopeMachine =>
        "all users",
        "todos os usuários";
    CliProgramsHeader =>
        "Installed programs ({n}). The size is what each installer reports, not a measured size. WinDevCleaner never runs an uninstall command: copy one into your own terminal if you want it.",
        "Programas instalados ({n}). O tamanho é o que cada instalador informa, não um tamanho medido. O WinDevCleaner nunca executa um comando de desinstalação: copie um para o seu próprio terminal se quiser.";
    CliProgramsNone =>
        "No installed programs were found in the uninstall registry keys.",
        "Nenhum programa instalado foi encontrado nas chaves de desinstalação do registro.";
    CliProgramsNoSize =>
        "no size reported",
        "sem tamanho informado";
    CliProgramsNoCommand =>
        "no uninstall command recorded",
        "nenhum comando de desinstalação registrado";
    CliProgramsUninstall =>
        "uninstall: {command}",
        "desinstalar: {command}";
    CliProgramsQuiet =>
        "quiet uninstall: {command}",
        "desinstalar em silêncio: {command}";
    CliProgramsReadError =>
        "Could not read part of the registry: {error}. Folders left behind were not compared this time.",
        "Não foi possível ler parte do registro: {error}. As pastas deixadas para trás não foram comparadas desta vez.";
    CliProgramsLeftoversHeader =>
        "Folders left behind by programs uninstalled since the last look (candidates only; a person must confirm each):",
        "Pastas deixadas por programas desinstalados desde a última consulta (só candidatas; uma pessoa precisa confirmar cada uma):";
    CliProgramsLeftoversNone =>
        "No program was uninstalled since the last look that left a folder named exactly like it or its publisher.",
        "Nenhum programa desinstalado desde a última consulta deixou uma pasta com exatamente o seu nome ou o do fabricante.";
}
