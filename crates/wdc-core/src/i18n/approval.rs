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
        "The other {n} items go to quarantine.",
        "Os outros {n} itens vão para a quarentena.";
    AppRestMovesOne =>
        "The other item goes to quarantine.",
        "O outro item vai para a quarentena.";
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
        "{n} regenerable caches",
        "{n} caches regeneráveis";
    AppCountCachesOne =>
        "1 regenerable cache",
        "1 cache regenerável";
    AppCountLeftovers =>
        "{n} install leftovers",
        "{n} sobras de instalação";
    AppCountLeftoversOne =>
        "1 install leftover",
        "1 sobra de instalação";
    AppCountAppManaged =>
        "{n} items managed by their apps",
        "{n} itens gerenciados pelos apps";
    AppCountAppManagedOne =>
        "1 item managed by its app",
        "1 item gerenciado pelo app";
    AppCountNeverTouch =>
        "{n} items never to be touched",
        "{n} itens que não se deve tocar";
    AppCountNeverTouchOne =>
        "1 item never to be touched",
        "1 item que não se deve tocar";
    AppListAnd =>
        "{first} and {last}",
        "{first} e {last}";
    AppLeftOutCount =>
        "{n} items were left out, at the end of the list.",
        "{n} itens ficaram de fora, no fim da lista.";
    AppLeftOutCountOne =>
        "1 item was left out, at the end of the list.",
        "1 item ficou de fora, no fim da lista.";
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
        "Open a row to see its cost.",
        "Abra uma linha para ver o custo.";
    AppCostShown =>
        "The cost of each item is in the list.",
        "O custo de cada item está na lista.";
    AppHappensUnknown =>
        "The cost of {n} items is unknown",
        "O custo de {n} itens é desconhecido";
    AppHappensUnknownOne =>
        "The cost of 1 item is unknown",
        "O custo de 1 item é desconhecido";
    AppRuleNotKnown =>
        "This version does not know their rules.",
        "Esta versão não conhece as regras deles.";
    AppRuleNotKnownOne =>
        "This version does not know its rule.",
        "Esta versão não conhece a regra dele.";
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
        "What is deleted cannot be restored.",
        "O que é apagado não pode ser restaurado.";
    AppUndoSomeDetail =>
        "{d} items are deleted for good.",
        "{d} itens são apagados de vez.";
    AppUndoSomeDetailOne =>
        "1 item is deleted for good.",
        "1 item é apagado de vez.";
    AppUndoRest =>
        "The other {n} wait in the quarantine, where Restore puts them back, unless their programs have created those folders again.",
        "Os outros {n} esperam na quarentena, de onde o Restaurar os devolve, a não ser que os programas já tenham criado as pastas de novo.";
    AppUndoRestOne =>
        "The other one waits in the quarantine, where Restore puts it back, unless the program has created that folder again.",
        "O outro espera na quarentena, de onde o Restaurar o devolve, a não ser que o programa já tenha criado a pasta de novo.";
    AppNotTouched =>
        "{n} items are not touched: this version does not know their rules.",
        "{n} itens não são alterados: esta versão não conhece as regras deles.";
    AppNotTouchedOne =>
        "1 item is not touched: this version does not know its rule.",
        "1 item não é alterado: esta versão não conhece a regra dele.";
    AppItemNotTouched =>
        "Not touched: this version does not know its rule.",
        "Não é alterado: esta versão não conhece a regra dele.";
    AppCannotAct =>
        "{n} items are not touched: this version does not move items of their rules.",
        "{n} itens não são alterados: esta versão não move itens das regras deles.";
    AppCannotActOne =>
        "1 item is not touched: this version does not move items of its rule.",
        "1 item não é alterado: esta versão não move itens da regra dele.";
    AppItemCannotAct =>
        "Not touched: this version does not move items of its rule.",
        "Não é alterado: esta versão não move itens da regra dele.";
    AppTitleNothing =>
        "Nothing in this plan can be moved by this version",
        "Nada neste plano pode ser movido por esta versão";
    AppTitleEmpty =>
        "This plan is empty",
        "Este plano está vazio";
    AppApproveNothing =>
        "Approve is off: nothing in this plan can be moved by this version.",
        "O Aprovar está desligado: nada neste plano pode ser movido por esta versão.";
    AppApproveEmpty =>
        "Approve is off: there is nothing to approve.",
        "O Aprovar está desligado: não há o que aprovar.";
    AppFreedNothing =>
        "0 GB",
        "0 GB";
    AppFreedNothingDetail =>
        "Nothing leaves its place.",
        "Nada sai do lugar.";
    AppHappensNothing =>
        "Nothing changes",
        "Nada muda";
    AppUndoNothing =>
        "Nothing to undo",
        "Nada a desfazer";
    AppItemsHeading =>
        "Items",
        "Itens";
    AppWholePlan =>
        "Your answer covers the whole plan",
        "Sua resposta vale para o plano inteiro";
    AppWholePlanEarly =>
        "Your answer covers the whole plan. Deleting before 7 days needs every reason opened here.",
        "Sua resposta vale para o plano inteiro. Apagar antes de 7 dias exige abrir aqui todos os motivos.";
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
        "Of {size} in the last scan",
        "De {size} na última análise";
    AppRingPlanOnly =>
        "This plan, one part per item",
        "Este plano, uma parte por item";
    AppTitleMoveOne =>
        "Move 1 item to quarantine",
        "Mover 1 item para a quarentena";
    AppTitleDeleteOne =>
        "Delete 1 item for good",
        "Apagar de vez 1 item";
    AppCardItemOne =>
        "1 item",
        "1 item";
    AppActMoveOne =>
        "Move 1 item ({size}) of WinDevCleaner plan {hash} to quarantine",
        "Mover 1 item ({size}) do plano {hash} do WinDevCleaner para a quarentena";
    AppActDelete =>
        "Delete {n} items ({size}) of WinDevCleaner plan {hash} for good",
        "Apagar de vez {n} itens ({size}) do plano {hash} do WinDevCleaner";
    AppActDeleteOne =>
        "Delete 1 item ({size}) of WinDevCleaner plan {hash} for good",
        "Apagar de vez 1 item ({size}) do plano {hash} do WinDevCleaner";
    AppActDeleteSome =>
        "Delete {d} of {n} items of WinDevCleaner plan {hash} for good and move the others to quarantine",
        "Apagar de vez {d} de {n} itens do plano {hash} do WinDevCleaner e mover os outros para a quarentena";
    AppActDeleteSomeOne =>
        "Delete {d} of {n} items of WinDevCleaner plan {hash} for good and move the other one to quarantine",
        "Apagar de vez {d} de {n} itens do plano {hash} do WinDevCleaner e mover o outro para a quarentena";
    AppActRestore =>
        "Restore {path} from the WinDevCleaner quarantine",
        "Restaurar {path} da quarentena do WinDevCleaner";
    AppActDeleteHeld =>
        "Delete {n} items ({size}) from the WinDevCleaner quarantine for good",
        "Apagar de vez {n} itens ({size}) da quarentena do WinDevCleaner";
    AppActDeleteHeldOne =>
        "Delete 1 item ({size}) from the WinDevCleaner quarantine for good",
        "Apagar de vez 1 item ({size}) da quarentena do WinDevCleaner";
    AppUnseenDelete =>
        "{n} of {m} lines not shown yet. Scroll through the whole list to enable Approve.",
        "{n} de {m} linhas ainda não apareceram. Role a lista inteira para liberar o Aprovar.";
    AppUnseenDeleteLast =>
        "{n} of {m} lines not shown yet. Scroll through the whole list to enable Approve.",
        "{n} de {m} linhas ainda não apareceu. Role a lista inteira para liberar o Aprovar.";
    AppUnseenDeleteOne =>
        "The line was not shown yet. Scroll through the whole list to enable Approve.",
        "A linha ainda não apareceu. Role a lista inteira para liberar o Aprovar.";
    AppUnseenDeleteForGood =>
        "{n} of {m} items not shown yet. Scroll through the whole list to enable Delete for good.",
        "{n} de {m} itens ainda não apareceram. Role a lista inteira para liberar o Apagar de vez.";
    AppUnseenDeleteForGoodLast =>
        "{n} of {m} items not shown yet. Scroll through the whole list to enable Delete for good.",
        "{n} de {m} itens ainda não apareceu. Role a lista inteira para liberar o Apagar de vez.";
    AppUnseenDeleteForGoodOne =>
        "The item was not shown yet. Scroll through the whole list to enable Delete for good.",
        "O item ainda não apareceu. Role a lista inteira para liberar o Apagar de vez.";
    AppUnseenMove =>
        "{n} of {m} lines not shown yet. The items moved wait 7 days in the quarantine before they can be deleted.",
        "{n} de {m} linhas ainda não apareceram. Os itens movidos esperam 7 dias na quarentena antes de poderem ser apagados.";
    AppUnseenMoveLast =>
        "{n} of {m} lines not shown yet. The items moved wait 7 days in the quarantine before they can be deleted.",
        "{n} de {m} linhas ainda não apareceu. Os itens movidos esperam 7 dias na quarentena antes de poderem ser apagados.";
    AppUnseenMoveOne =>
        "The line was not shown yet. The item moved waits 7 days in the quarantine before it can be deleted.",
        "A linha ainda não apareceu. O item movido espera 7 dias na quarentena antes de poder ser apagado.";
    AppUnseenMoveOfOne =>
        "{n} of {m} lines not shown yet. The item moved waits 7 days in the quarantine before it can be deleted.",
        "{n} de {m} linhas ainda não apareceram. O item movido espera 7 dias na quarentena antes de poder ser apagado.";
    AppUnseenMoveOfOneLast =>
        "{n} of {m} lines not shown yet. The item moved waits 7 days in the quarantine before it can be deleted.",
        "{n} de {m} linhas ainda não apareceu. O item movido espera 7 dias na quarentena antes de poder ser apagado.";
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
        "The reasons were not all on screen when you approved: the {n} items moved wait 7 days in the quarantine before they can be deleted.",
        "Os motivos não apareceram todos na aprovação: os {n} itens movidos esperam 7 dias na quarentena antes de poderem ser apagados.";
    AppMovedUnexplainedOne =>
        "The reasons were not all on screen when you approved: the item moved waits 7 days in the quarantine before it can be deleted.",
        "Os motivos não apareceram todos na aprovação: o item movido espera 7 dias na quarentena antes de poder ser apagado.";
    AppRowTitleNothing =>
        "Nothing here can be moved",
        "Nada aqui pode ser movido";
    AppRowRestorable =>
        "Can be restored",
        "Dá para restaurar";
    AppRowRestorableHow =>
        "nothing is deleted by itself",
        "nada é apagado sozinho";
    AppRowUndoNone =>
        "Cannot be undone",
        "Não dá para desfazer";
    AppRowUndoSome =>
        "{d} of {n} items cannot be undone",
        "Não dá para desfazer {d} de {n} itens";
    AppRowUndoSomeRest =>
        "the others go to quarantine",
        "os outros vão para a quarentena";
    AppRowUndoSomeRestOne =>
        "the other one goes to quarantine",
        "o outro vai para a quarentena";
    AppRowFreedNone =>
        "0 GB freed now",
        "0 GB liberados agora";
    AppRowFreedLater =>
        "up to {size} once the quarantine is deleted",
        "até {size} ao apagar a quarentena";
    AppRowFreedUpTo =>
        "Up to {size} freed",
        "Até {size} liberados";
    AppRowNotTouched =>
        "{n} items are not touched",
        "{n} itens não são alterados";
    AppRowNotTouchedOne =>
        "1 item is not touched",
        "1 item não é alterado";
    AppRowSeeList =>
        "the list says which",
        "veja quais na lista";
    AppRowSeeListOne =>
        "the list says which",
        "veja qual na lista";
    AppRowNoneNow =>
        "None may be deleted now",
        "Nenhum pode ser apagado agora";
    AppRowAllMove =>
        "they all go to quarantine",
        "todos vão para a quarentena";
    AppKeyMove =>
        "Can be restored · 0 GB now",
        "Dá para restaurar · 0 GB agora";
    AppKeyDelete =>
        "Cannot be undone · up to {size}",
        "Não dá para desfazer · até {size}";
    AppSignItems =>
        "{n} of {m} lines not seen yet.",
        "Falta ver {n} de {m} linhas.";
    AppSignItemsTiny =>
        "{n} of {m} not seen.",
        "Falta ver {n} de {m}.";
    AppSignItem =>
        "Line not seen yet.",
        "Falta ver a linha.";
    AppSignThenMove =>
        "Deleting will wait 7 days.",
        "Apagar, só após 7 dias.";
    AppSignThenMoveTiny =>
        "Deleting will wait 7 days.",
        "Apagar, só após 7 dias.";
    AppSignThenDelete =>
        "Scroll through them all to delete.",
        "Role a lista toda para poder apagar.";
    AppSignThenDeleteTiny =>
        "Scroll through all to delete.",
        "Role tudo para apagar.";
    AppSignThenApprove =>
        "Scroll through them all to approve.",
        "Role a lista toda para poder aprovar.";
    AppSignThenApproveTiny =>
        "Scroll through all to approve.",
        "Role tudo para aprovar.";
    AppNoHelloClick =>
        "No Windows Hello: this click itself approves.",
        "Sem Windows Hello: este clique já aprova.";
    AppNoHelloDelete =>
        "No Windows Hello: the click itself deletes for good.",
        "Sem Windows Hello: o clique já apaga de vez.";
    AppHelloNow =>
        "Confirm in Windows Hello.",
        "Confirme no Windows Hello.";
    AppSignThenClick =>
        "This click approves.",
        "Este clique já aprova.";
    AppSignItemsPlan =>
        "{n} of {m} in the plan not seen yet.",
        "Falta ver {n} de {m} do plano.";
    AppSignItemsPlanTiny =>
        "{n} of {m} in plan unseen.",
        "Falta ver {n} de {m} do plano.";
    AppSignShortMove =>
        "7-day wait.",
        "Apagar, só após 7 dias.";
    AppSignShortDelete =>
        "Scroll to delete.",
        "Role tudo para apagar.";
    AppSignShortApprove =>
        "Scroll to approve.",
        "Role tudo para aprovar.";
    AppRowFreedLaterAlone =>
        "Up to {size} once the quarantine is deleted",
        "Até {size} ao apagar a quarentena";
    AppApproveOff =>
        "Approve is off.",
        "O Aprovar está desligado.";
    AppDetails =>
        "Details",
        "Detalhes";
    AppDetailsSevenDaysOne =>
        "The item waits 7 days before it can be deleted.",
        "O item espera 7 dias antes de poder ser apagado.";
    AppDetailsSevenDays =>
        "The items wait 7 days before they can be deleted.",
        "Os itens esperam 7 dias antes de poderem ser apagados.";
    AppDetailsEarly =>
        "Caches and leftovers can go earlier only if every reason was on screen here.",
        "Caches e sobras só saem antes se todos os motivos tiverem aparecido aqui.";
    AppDetailsPlan =>
        "Plan {hash}",
        "Plano {hash}";
    AppUnseenMoveOneRow =>
        "The line was not shown yet. The items moved wait 7 days in the quarantine before they can be deleted.",
        "A linha ainda não apareceu. Os itens movidos esperam 7 dias na quarentena antes de poderem ser apagados.";
    AppHeadDelete =>
        "Delete {size}",
        "Apagar {size}";
    AppHeadMove =>
        "Move {size} to quarantine",
        "Mover {size} para a quarentena";
    AppHeadSome =>
        "Delete {deleted}, move {moved}",
        "Apagar {deleted}, mover {moved}";
    AppLineSomeGone =>
        "What is deleted cannot come back",
        "O que for apagado não volta";
    AppLineMove =>
        "Can be restored. Frees no space until the quarantine is deleted.",
        "Dá para restaurar. Só libera espaço ao apagar a quarentena.";
    AppEarlyLine =>
        "To delete before 7 days, open every row and read it to the end.",
        "Para apagar antes de 7 dias, abra todas as linhas e veja até o fim.";
    AppUnseenRowsForGood =>
        "{n} of {m} lines not shown yet. Scroll through the whole list to enable Delete for good.",
        "{n} de {m} linhas ainda não apareceram. Role a lista inteira para liberar o Apagar de vez.";
    AppUnseenRowsForGoodLast =>
        "{n} of {m} lines not shown yet. Scroll through the whole list to enable Delete for good.",
        "{n} de {m} linhas ainda não apareceu. Role a lista inteira para liberar o Apagar de vez.";
    AppUnseenRowsForGoodOne =>
        "The line was not shown yet. Scroll through the whole list to enable Delete for good.",
        "A linha ainda não apareceu. Role a lista inteira para liberar o Apagar de vez.";
}
