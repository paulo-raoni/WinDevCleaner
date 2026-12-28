//! Quarantine screen of the app.

messages! {
    AppHeldTitle =>
        "{size} waiting for you",
        "{size} esperando você";
    AppHeldLead =>
        "Still on the disk. Restore, or delete to free the space.",
        "Ainda ocupa o disco. Restaure, ou apague para liberar.";
    AppHeldLeadGrouped =>
        "{n} items, still on the disk. The largest come first.",
        "{n} itens, ainda no disco. Os maiores vêm primeiro.";
    AppHeldRingEmpty =>
        "Nothing in quarantine",
        "Nada na quarentena";
    AppHeldRingUnder =>
        "in quarantine",
        "na quarentena";
    AppHeldRingCaption =>
        "The inner ring is the quarantine.",
        "O anel de dentro é a quarentena.";
    AppHeldEmpty =>
        "The quarantine is empty",
        "A quarentena está vazia";
    AppHeldEmptyLead =>
        "What you move here can come back with one click.",
        "O que você mandar para cá pode voltar com um clique.";
    AppHeldEmptyGo =>
        "See what can be cleaned",
        "Ver o que dá para limpar";
    AppSectionNow =>
        "Can be deleted now",
        "Pode apagar agora";
    AppSectionWaiting =>
        "Still waiting the 7 days",
        "Ainda esperando 7 dias";
    AppMayGo =>
        "Can be deleted",
        "Pode apagar";
    AppDaysLeft =>
        "{n} days left",
        "Faltam {n} dias";
    AppDaysLeftOne =>
        "1 day left",
        "Falta 1 dia";
    AppDaysHere =>
        "{n} days here",
        "Aqui há {n} dias";
    AppDaysHereOne =>
        "1 day here",
        "Aqui há 1 dia";
    AppDaysHereToday =>
        "Here since today",
        "Chegou hoje";
    AppDeleteReady =>
        "Delete the {n} that can go…",
        "Apagar os {n} que já podem sair…";
    AppDeleteReadyOne =>
        "Delete the one that can go…",
        "Apagar o que já pode sair…";
    AppWaitsUnseenSome =>
        "{n} of these wait because the reasons were not all on screen when they were approved.",
        "{n} destes esperam porque os motivos não apareceram todos na aprovação.";
    AppWaitsAlways =>
        "This kind of item always waits the 7 days.",
        "Este tipo de item sempre espera os 7 dias.";
    AppConfirmDeleteShort =>
        "Delete {n} items for good?",
        "Apagar {n} itens de vez?";
    AppConfirmDeleteShortOne =>
        "Delete 1 item for good?",
        "Apagar 1 item de vez?";
    AppHeldNoUndo =>
        "Cannot be undone.",
        "Não dá para desfazer.";
    AppUnseenPurgeShort =>
        "{n} of {m} not shown yet. Scroll the list.",
        "{n} de {m} não apareceram. Role a lista.";
    AppUnseenPurgeShortLast =>
        "{n} of {m} not shown yet. Scroll the list.",
        "{n} de {m} não apareceu. Role a lista.";
    AppUnseenPurgeShortOne =>
        "Not shown yet. Scroll the list.",
        "Ainda não apareceu. Role a lista.";
    AppWasIn =>
        "Was in",
        "Estava em";
    AppWhy =>
        "Why",
        "Por quê";
    AppKeptAt =>
        "Kept at",
        "Guardado em";
    AppHereFor =>
        "Here",
        "Aqui";
    AppWaitFor =>
        "Wait",
        "Espera";
    AppExistsAgain =>
        "Not restored: this folder exists again.",
        "Não restaurado: esta pasta existe de novo.";
    AppExistsAgainFile =>
        "Not restored: this file exists again.",
        "Não restaurado: este arquivo existe de novo.";
    AppExistsAgainAny =>
        "Not restored: something is in its place again.",
        "Não restaurado: há algo no lugar dele de novo.";
    AppExistsAgainOld =>
        "In its old place",
        "No lugar antigo";
    AppExistsAgainHeld =>
        "In the quarantine",
        "Na quarentena";
    AppExistsAgainDo =>
        "Both are kept. Rename or remove the one in its old place, then restore.",
        "Os dois foram mantidos. Renomeie ou remova o que está no lugar antigo e restaure.";
    AppRestored =>
        "Restored {path}.",
        "{path} restaurado.";
    AppRefused =>
        "Refused: {why}",
        "Recusado: {why}";
    AppDeleted =>
        "Deleted for good. Items: {n}, {size}.",
        "Apagado de vez. Itens: {n}, {size}.";
    AppRestore =>
        "Restore",
        "Restaurar";
    AppConfirmDelete =>
        "Delete {n} items for good ({size})? This cannot be undone.",
        "Apagar de vez {n} itens ({size})? Isto não pode ser desfeito.";
    AppConfirmDeleteOne =>
        "Delete 1 item for good ({size})? This cannot be undone.",
        "Apagar de vez 1 item ({size})? Isto não pode ser desfeito.";
    AppDeleteForGood =>
        "Delete for good",
        "Apagar de vez";
    AppUnseenPurge =>
        "{n} of {m} items not shown yet. Scroll through the whole list to enable Delete for good.",
        "{n} de {m} itens ainda não apareceram. Role a lista inteira para liberar o Apagar de vez.";
    AppCancel =>
        "Cancel",
        "Cancelar";
    AppClickDeletes =>
        "Windows Hello is not set up on this PC: the click on Delete for good itself approves.",
        "O Windows Hello não está configurado neste PC: o próprio clique em Apagar de vez aprova.";
    AppClickRestores =>
        "Windows Hello is not set up on this PC: the click on Restore itself approves.",
        "O Windows Hello não está configurado neste PC: o próprio clique em Restaurar aprova.";
    AppNothingToDelete =>
        "Nothing to delete yet: items wait 7 days in the quarantine. Only caches and leftovers can go earlier, and only if the reasons of the whole list were on screen when they were approved.",
        "Ainda não há o que apagar: os itens esperam 7 dias na quarentena. Só caches e sobras podem sair antes, e só se os motivos da lista inteira apareceram na tela na aprovação.";
    AppNothingDeleted =>
        "Nothing was deleted.",
        "Nada foi apagado.";
    AppNotDeleted =>
        "Not deleted: {path}: {why}",
        "Não apagado: {path}: {why}";
    AppNoneDeletedCompletely =>
        "No item was deleted completely.",
        "Nenhum item foi apagado por completo.";
    AppDeletedInPart =>
        "{path}: could not be deleted completely; part of it may be gone ({why}).",
        "{path}: não foi possível apagar por completo; parte pode já ter sido apagada ({why}).";
    AppNotAsListed =>
        "it was no longer there as listed",
        "já não estava lá como na lista";
    AppHeldTwice =>
        "the quarantine holds more than one item with its id, so none was touched",
        "a quarentena guarda mais de um item com o id dele, então nenhum foi alterado";
    AppWaitsUnseen =>
        "The reasons were not all on screen when it was approved: it waits the 7 days.",
        "Os motivos não apareceram todos na aprovação: ele espera os 7 dias.";
    AppChangingFor =>
        "Working on the change: {secs} s",
        "Fazendo a mudança: {secs} s";
}
