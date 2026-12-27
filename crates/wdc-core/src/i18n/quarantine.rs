//! Quarantine screen of the app.

messages! {
    AppHeldEmpty =>
        "The quarantine is empty.",
        "A quarentena está vazia.";
    AppHeld =>
        "Items held: {n}, {size}. They free nothing until you delete them.",
        "Itens guardados: {n}, {size}. Eles não liberam nada até você apagá-los.";
    AppHeldLine =>
        "{rule} · days in quarantine: {days} · kept at {stored}",
        "{rule} · dias na quarentena: {days} · guardado em {stored}";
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
    AppPurgeOld =>
        "Delete items older than 7 days",
        "Apagar itens com mais de 7 dias";
    AppPurgeNow =>
        "Delete caches and leftovers now",
        "Apagar caches e sobras agora";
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
