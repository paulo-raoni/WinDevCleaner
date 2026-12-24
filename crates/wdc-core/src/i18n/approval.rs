//! Approval card of the app and the result it shows.

messages! {
    AppApprovalTitle =>
        "{client} asks you to approve this plan",
        "{client} pede sua aprovação para este plano";
    AppApprovalTitleYou =>
        "Approve this plan?",
        "Aprovar este plano?";
    AppApproveHello =>
        "Approve with Windows Hello",
        "Aprovar com o Windows Hello";
    AppApproveClick =>
        "Approve",
        "Aprovar";
    AppReject =>
        "Reject",
        "Recusar";
    AppFreeSpace =>
        "Free space on {volume}: {before} before, {after} after.",
        "Espaço livre em {volume}: {before} antes, {after} depois.";
    AppActDelete =>
        "Delete {n} items ({size}) of WinDevCleaner plan {hash} for good",
        "Apagar {n} itens ({size}) do plano {hash} do WinDevCleaner de vez";
    AppActDeleteSome =>
        "Delete {d} of {n} items of WinDevCleaner plan {hash} for good and move the others to quarantine",
        "Apagar {d} de {n} itens do plano {hash} do WinDevCleaner de vez e mover os outros para a quarentena";
    AppActRestore =>
        "Restore {path} from the WinDevCleaner quarantine",
        "Restaurar {path} da quarentena do WinDevCleaner";
    AppActDeleteHeld =>
        "Delete {n} items ({size}) from the WinDevCleaner quarantine for good",
        "Apagar {n} itens ({size}) da quarentena do WinDevCleaner de vez";
    AppTimeLeft =>
        "Time left to answer: {time}",
        "Tempo para responder: {time}";
    AppUnseenDelete =>
        "{n} of {m} items not shown yet. Scroll through the whole list to enable Approve.",
        "{n} de {m} itens ainda não apareceram. Role a lista inteira para liberar o Aprovar.";
    AppUnseenMove =>
        "{n} of {m} items not shown yet. If you approve now, all the items wait 7 days in the quarantine before they can be deleted.",
        "{n} de {m} itens ainda não apareceram. Se aprovar agora, todos os itens esperam 7 dias na quarentena antes de poderem ser apagados.";
    AppHelloWillShow =>
        "Windows Hello will show: {act}",
        "O Windows Hello vai mostrar: {act}";
    AppClickApproves =>
        "Windows Hello is not set up on this PC: the click on Approve itself approves.",
        "O Windows Hello não está configurado neste PC: o próprio clique em Aprovar aprova.";
    AppMovedUnexplained =>
        "The list was not all shown when you approved: the {n} items moved wait 7 days in the quarantine before they can be deleted.",
        "A lista não apareceu inteira quando você aprovou: os {n} itens movidos esperam 7 dias na quarentena antes de poderem ser apagados.";
}
