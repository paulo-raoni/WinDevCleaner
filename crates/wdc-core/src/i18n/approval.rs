//! Approval card of the app and the result it shows.

messages! {
    AppApprovalTitle =>
        "{client} asks for your approval",
        "{client} pede a sua aprovação";
    AppApprovalTitleYou =>
        "You drafted this plan",
        "Você montou este plano";
    AppApproveHello =>
        "Approve with Windows Hello",
        "Aprovar com o Windows Hello";
    AppApproveClick =>
        "Approve",
        "Aprovar";
    AppReject =>
        "Reject",
        "Recusar";
    AppDeleteHello =>
        "Delete for good with Windows Hello",
        "Apagar de vez com o Windows Hello";
    AppPlanHash =>
        "plan {hash}",
        "plano {hash}";
    AppTimeToDecide =>
        "to decide",
        "para decidir";
    AppTitleMove =>
        "Move {n} items to quarantine",
        "Mover {n} itens para a quarentena";
    AppTitleDelete =>
        "Delete {n} items for good",
        "Apagar de vez {n} itens";
    AppTitleDeleteSome =>
        "Delete {d} of {n} items for good",
        "Apagar de vez {d} de {n} itens";
    AppRestMoves =>
        "The rest ({n}) go to quarantine.",
        "O resto ({n}) vai para a quarentena.";
    AppNoneDeletableNow =>
        "None of these items may be deleted now. Approve waits until you have seen the list.",
        "Nenhum destes itens pode ser apagado agora. O Aprovar espera até você ver a lista.";
    AppCardLeaves =>
        "What leaves",
        "O que sai";
    AppCardSpace =>
        "Space freed",
        "Espaço liberado";
    AppCardHappens =>
        "What may happen",
        "O que pode acontecer";
    AppCardUndo =>
        "How to undo",
        "Como desfazer";
    AppCardItems =>
        "{n} items",
        "{n} itens";
    AppCountCaches =>
        "Regenerable caches: {n}",
        "Caches regeneráveis: {n}";
    AppCountLeftovers =>
        "Install leftovers: {n}",
        "Sobras de instalação: {n}";
    AppCountAppManaged =>
        "Managed by their apps: {n}",
        "Gerenciados pelos apps: {n}";
    AppCountNeverTouch =>
        "Never to be touched: {n}",
        "Não se deve tocar: {n}";
    AppLeftOutCount =>
        "Left out, at the end of the list: {n}.",
        "De fora, no fim da lista: {n}.";
    AppLeftOut =>
        "Left out of the plan",
        "Ficaram de fora do plano";
    AppFreedNow =>
        "0 GB now",
        "0 GB agora";
    AppFreedLater =>
        "Up to {size} returns only when you delete the quarantine.",
        "Até {size} só voltam quando você apagar a quarentena.";
    AppFreedUpTo =>
        "Up to {size}",
        "Até {size}";
    AppFreedAfter =>
        "Right after you confirm.",
        "Logo depois da sua confirmação.";
    AppFreedRestLater =>
        "The rest frees when the quarantine is deleted.",
        "O resto é liberado quando a quarentena for apagada.";
    AppHappensCache =>
        "Some programs are slow once",
        "Alguns programas ficam lentos uma vez";
    AppHappensLeftover =>
        "Old install files go away",
        "Saem arquivos de instalações antigas";
    AppHappensAppManaged =>
        "An app may have to set this up again",
        "Um app pode ter que recriar isso";
    AppHappensNeverTouch =>
        "Something may stop working",
        "Alguma coisa pode parar de funcionar";
    AppHappensSeveral =>
        "It depends on each item",
        "Depende de cada item";
    AppCostInList =>
        "The cost of each item is in the list.",
        "O custo de cada item está na lista.";
    AppHappensUnknown =>
        "Items with an unknown cost: {n}",
        "Itens sem custo conhecido: {n}";
    AppRuleNotKnown =>
        "This version does not know their rule.",
        "Esta versão não conhece a regra deles.";
    AppUndoMove =>
        "Quarantine, Restore button",
        "Quarentena, botão Restaurar";
    AppUndoMoveDetail =>
        "Nothing is deleted by itself. Until a person deletes it, Restore puts it back, unless the program has created that folder again.",
        "Nada é apagado sozinho. Até uma pessoa apagar, o Restaurar devolve o item, a não ser que o programa já tenha criado a pasta de novo.";
    AppUndoNone =>
        "This cannot be undone",
        "Não dá para desfazer";
    AppUndoNoneDetail =>
        "Nothing stays in the quarantine. There is no Restore.",
        "Nada fica na quarentena. Não tem como restaurar.";
    AppUndoSomeDetail =>
        "Deleted for good: {d}. The rest ({n}) wait in the quarantine, where Restore puts them back.",
        "Apagados de vez: {d}. O resto ({n}) espera na quarentena, de onde o Restaurar devolve.";
    AppItemsHeading =>
        "Items",
        "Itens";
    AppWholePlan =>
        "Your answer covers the whole plan",
        "Sua resposta vale para o plano inteiro";
    AppRuleUnknown =>
        "Unknown rule: {rule}",
        "Regra desconhecida: {rule}";
    AppRingChanges =>
        "changes place",
        "mudam de lugar";
    AppRingLeaves =>
        "leaves the disk",
        "saem do disco";
    AppRingMoveCaption =>
        "The slice set apart moves to the quarantine ring. It stays on the disk and can return.",
        "A fatia destacada vai para o anel da quarentena. Ela continua no disco e pode voltar.";
    AppRingDeleteCaption =>
        "The striped slice leaves the disk for good.",
        "A fatia listrada sai do disco de vez.";
    AppRingSomeCaption =>
        "The striped slice leaves the disk. The plain one moves to the quarantine ring.",
        "A fatia listrada sai do disco. A lisa vai para o anel da quarentena.";
    AppRingOfScan =>
        "Of {size} in the last scan.",
        "De {size} na última análise.";
    AppRingPlanOnly =>
        "The ring shows this plan alone, one part per item.",
        "O anel mostra só este plano, uma parte por item.";
    AppTitleMoveOne =>
        "Move 1 item to quarantine",
        "Mover 1 item para a quarentena";
    AppTitleDeleteOne =>
        "Delete 1 item for good",
        "Apagar de vez 1 item";
    AppCardItemOne =>
        "1 item",
        "1 item";
    AppFreeSpace =>
        "Free space on {volume}: {before} before, {after} after.",
        "Espaço livre em {volume}: {before} antes, {after} depois.";
    AppActDelete =>
        "Delete {n} items ({size}) of WinDevCleaner plan {hash} for good",
        "Apagar de vez {n} itens ({size}) do plano {hash} do WinDevCleaner";
    AppActDeleteSome =>
        "Delete {d} of {n} items of WinDevCleaner plan {hash} for good and move the others to quarantine",
        "Apagar de vez {d} de {n} itens do plano {hash} do WinDevCleaner e mover os outros para a quarentena";
    AppActRestore =>
        "Restore {path} from the WinDevCleaner quarantine",
        "Restaurar {path} da quarentena do WinDevCleaner";
    AppActDeleteHeld =>
        "Delete {n} items ({size}) from the WinDevCleaner quarantine for good",
        "Apagar de vez {n} itens ({size}) da quarentena do WinDevCleaner";
    AppUnseenDelete =>
        "{n} of {m} items not shown yet. Scroll through the whole list to enable Approve.",
        "{n} de {m} itens ainda não apareceram. Role a lista inteira para liberar o Aprovar.";
    AppUnseenDeleteForGood =>
        "{n} of {m} items not shown yet. Scroll through the whole list to enable Delete for good.",
        "{n} de {m} itens ainda não apareceram. Role a lista inteira para liberar o Apagar de vez.";
    AppUnseenMove =>
        "{n} of {m} items not shown yet. If you approve now, all the items wait 7 days in the quarantine before they can be deleted.",
        "{n} de {m} itens ainda não apareceram. Se aprovar agora, todos os itens esperam 7 dias na quarentena antes de poderem ser apagados.";
    AppNotStarted =>
        "It could not start ({detail}). Nothing was changed.",
        "Não foi possível começar ({detail}). Nada foi alterado.";
    AppHelloWillShow =>
        "Windows Hello will show: {act}",
        "O Windows Hello vai mostrar: {act}";
    AppClickApproves =>
        "Windows Hello is not set up on this PC: the click on Approve itself approves.",
        "O Windows Hello não está configurado neste PC: o próprio clique em Aprovar aprova.";
    AppClickApprovesDelete =>
        "Windows Hello is not set up on this PC: the click on Delete for good itself approves.",
        "O Windows Hello não está configurado neste PC: o próprio clique em Apagar de vez aprova.";
    AppMovedUnexplained =>
        "The list was not all shown when you approved: the {n} items moved wait 7 days in the quarantine before they can be deleted.",
        "A lista não apareceu inteira quando você aprovou: os {n} itens movidos esperam 7 dias na quarentena antes de poderem ser apagados.";
}
