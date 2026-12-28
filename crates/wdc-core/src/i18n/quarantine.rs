//! Quarantine screen of the app.

messages! {
    AppHeldTitle =>
        "{size} in quarantine",
        "{size} na quarentena";
    AppHeldLead =>
        "It still takes disk space.",
        "Ainda ocupa o disco.";
    AppHeldRingUnder =>
        "in quarantine",
        "na quarentena";
    AppHeldRingCaption =>
        "The inner ring is the quarantine.",
        "O anel de dentro é a quarentena.";
    AppHeldEmpty =>
        "Nothing in quarantine",
        "Nada na quarentena";
    AppHeldEmptyLead =>
        "What you move here can come back with one click.",
        "O que você mandar para cá pode voltar com um clique.";
    AppHeldEmptyGo =>
        "See what can be cleaned",
        "Ver o que dá para limpar";
    AppSectionNow =>
        "Can be deleted now: {size}",
        "Pode apagar agora: {size}";
    AppSectionWaiting =>
        "Still waiting the 7 days: {size}",
        "Ainda espera os 7 dias: {size}";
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
        "Less than 1 day here",
        "Aqui há menos de 1 dia";
    AppDaysHereRange =>
        "Here for {a} to {b} days",
        "Aqui há de {a} a {b} dias";
    AppDaysHereUpTo =>
        "Here for up to {b} days",
        "Aqui há até {b} dias";
    AppDaysHereUpToOne =>
        "Here for up to 1 day",
        "Aqui há até 1 dia";
    AppDeleteReady =>
        "Delete {n} items…",
        "Apagar {n} itens…";
    AppDeleteReadyOne =>
        "Delete 1 item…",
        "Apagar 1 item…";
    AppWaitsUnseenSome =>
        "{n} of these wait because the reasons were not all on screen when they were approved.",
        "{n} destes esperam porque os motivos não apareceram todos na aprovação.";
    AppWaitsUnseenOneOf =>
        "1 of these waits because the reasons were not all on screen when it was approved.",
        "1 destes espera porque os motivos não apareceram todos na aprovação.";
    AppDaysUpTo =>
        "Up to {d} days left.",
        "Faltam até {d} dias.";
    AppConfirmNoUndo =>
        "{n} items. This cannot be undone.",
        "{n} itens. Não dá para desfazer.";
    AppConfirmNoUndoOne =>
        "1 item. This cannot be undone.",
        "1 item. Não dá para desfazer.";
    AppConfirmRingUnder =>
        "to delete",
        "a apagar";
    AppWaitsAlways =>
        "This kind of item always waits the 7 days.",
        "Este tipo de item sempre espera os 7 dias.";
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
        "Delete {size} for good",
        "Apagar {size} de vez";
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
        "Nothing to delete yet.",
        "Ainda não há o que apagar.";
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
