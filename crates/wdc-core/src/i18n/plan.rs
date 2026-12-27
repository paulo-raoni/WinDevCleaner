//! Plan and result screens of the app.

messages! {
    AppDraftPlan =>
        "Draft a plan",
        "Montar um plano";
    AppDraftAnother =>
        "Draft another plan",
        "Montar outro plano";
    AppPlanNoneTitle =>
        "No plan yet",
        "Nenhum plano ainda";
    AppPlanNone =>
        "A plan is a list of what could be cleaned up, for you to review: drafting one, yourself or through an agent, changes nothing.",
        "Um plano é uma lista do que dá para limpar, para você revisar: montar um, por você ou por um agente, não muda nada.";
    AppPlanDrafting =>
        "Drafting a plan...",
        "Montando um plano...";
    AppPlanDraftingDetail =>
        "Your folders are being read. Nothing is changed.",
        "Suas pastas estão sendo lidas. Nada é alterado.";
    AppPlanFailed =>
        "The plan could not be drafted",
        "Não foi possível montar o plano";
    AppPlanFailedDo =>
        "Nothing was changed. Draft again; if it fails again, check that the disk has free space.",
        "Nada foi alterado. Monte de novo; se falhar outra vez, veja se o disco tem espaço livre.";
    AppPlanCount =>
        "{n} items. Nothing has changed yet.",
        "{n} itens. Nada mudou ainda.";
    AppPlanCountOne =>
        "1 item. Nothing has changed yet.",
        "1 item. Nada mudou ainda.";
    AppPlanCountStays =>
        "{items}, {k} stay where they are. Nothing has changed yet.",
        "{items}, {k} ficam onde estão. Nada mudou ainda.";
    AppPlanCountStaysOne =>
        "{items}, 1 stays where it is. Nothing has changed yet.",
        "{items}, 1 fica onde está. Nada mudou ainda.";
    AppPlanShortMove =>
        "Can be restored · 0 GB now",
        "Dá para restaurar · 0 GB agora";
    AppPlanShortDelete =>
        "Cannot be undone · up to {size}",
        "Não dá para desfazer · até {size}";
    AppPlanShortDeleteSome =>
        "{d} of {n} items cannot be undone",
        "Não dá para desfazer {d} de {n} itens";
    AppPlanMove =>
        "Move to quarantine",
        "Mover para a quarentena";
    AppPlanMoveDetail =>
        "Can be restored. Frees 0 GB now.",
        "Dá para restaurar. Libera 0 GB agora.";
    AppPlanDelete =>
        "Delete for good now",
        "Apagar de vez agora";
    AppPlanDeleteDetail =>
        "No way back. Frees up to {size}.",
        "Sem volta. Libera até {size}.";
    AppPlanDeleteSomeDetail =>
        "No way back. Deletes {d} of {n} items now and moves the others to quarantine. Frees up to {size}.",
        "Sem volta. Apaga {d} de {n} itens agora e move os outros para a quarentena. Libera até {size}.";
    AppPlanDeleteSomeOneDetail =>
        "No way back. Deletes {d} of {n} items now and moves the other one to quarantine. Frees up to {size}.",
        "Sem volta. Apaga {d} de {n} itens agora e move o outro para a quarentena. Libera até {size}.";
    AppPlanDeleteNone =>
        "None of these items may be deleted now.",
        "Nenhum destes itens pode ser apagado agora.";
    AppPlanStay =>
        "{n} items stay where they are.",
        "{n} itens ficam onde estão.";
    AppPlanStayOne =>
        "1 item stays where it is.",
        "1 item fica onde está.";
    AppApplyPlan =>
        "Move to quarantine...",
        "Mover para a quarentena...";
    AppApplyMoveShort =>
        "Move...",
        "Mover...";
    AppApplyPurgeNow =>
        "Delete for good now...",
        "Apagar de vez agora...";
    AppApplyDeleteShort =>
        "Delete for good...",
        "Apagar de vez...";
    AppPlanWhole =>
        "Either act covers the whole plan",
        "Os dois atos valem para o plano inteiro";
    AppPlanRingUnder =>
        "can be freed",
        "podem ser liberados";
    AppPlanRingCaption =>
        "The slice set apart is what this plan can move. Nothing has moved yet.",
        "A fatia destacada é o que este plano pode mover. Nada saiu do lugar ainda.";
    AppPlanRingScanned =>
        "in the last scan",
        "na última análise";
    AppRunningMove =>
        "Moving to the quarantine",
        "Movendo para a quarentena";
    AppRunningDelete =>
        "Deleting for good",
        "Apagando de vez";
    AppRunningGoesOn =>
        "You approved it, and it goes on until it ends.",
        "Você aprovou, e isso continua até terminar.";
    AppResultNothing =>
        "Nothing was moved",
        "Nada foi movido";
    AppResultNothingDetail =>
        "Items moved to quarantine: 0 of {m}. Nothing was deleted and no space was freed.",
        "Itens movidos para a quarentena: 0 de {m}. Nada foi apagado e nenhum espaço foi liberado.";
    AppResultMovedTitle =>
        "{size} moved",
        "{size} movidos";
    AppResultDeletedTitle =>
        "{size} deleted for good",
        "{size} apagados de vez";
    AppResultMovedDetail =>
        "Items moved to quarantine: {n} of {m}. Moving did not free space: they still take up the disk.",
        "Itens movidos para a quarentena: {n} de {m}. Mover não liberou espaço: eles ainda ocupam o disco.";
    AppResultMovedDetailOne =>
        "Items moved to quarantine: {n} of {m}. Moving did not free space: it still takes up the disk.",
        "Itens movidos para a quarentena: {n} de {m}. Mover não liberou espaço: ele ainda ocupa o disco.";
    AppResultNoneCompletely =>
        "Items moved to quarantine: {n} of {m}. None of them was deleted completely.",
        "Itens movidos para a quarentena: {n} de {m}. Nenhum deles foi apagado por completo.";
    AppResultNoneCompletelyOne =>
        "Items moved to quarantine: {n} of {m}. It was not deleted completely.",
        "Itens movidos para a quarentena: {n} de {m}. Ele não foi apagado por completo.";
    AppResultDeletedDetail =>
        "Items deleted for good: {d} of {m}. They cannot be restored.",
        "Itens apagados de vez: {d} de {m}. Não dá para restaurar.";
    AppResultDeletedDetailOne =>
        "Items deleted for good: {d} of {m}. It cannot be restored.",
        "Itens apagados de vez: {d} de {m}. Não dá para restaurar.";
    AppResultMixedDetail =>
        "Items moved to quarantine: {n} of {m}. Of those, deleted for good: {d}. What stays in quarantine still takes up the disk.",
        "Itens movidos para a quarentena: {n} de {m}. Desses, apagados de vez: {d}. O que fica na quarentena ainda ocupa o disco.";
    AppResultWaits =>
        "Can be deleted after 7 days.",
        "Dá para apagar a partir de 7 dias.";
    AppResultSomeMoved =>
        "Moved to quarantine: {n} of {m}.",
        "Movidos para a quarentena: {n} de {m}.";
    AppResultMoved =>
        "Moved",
        "Movido";
    AppResultDeleted =>
        "Deleted",
        "Apagado";
    AppResultNotDeleted =>
        "Moved, not deleted",
        "Movido, não apagado";
    AppResultInPart =>
        "Deleted in part",
        "Apagado em parte";
    AppResultFreed =>
        "Freed now",
        "Liberado agora";
    AppResultUnknown =>
        "Unknown",
        "Não se sabe";
    AppResultVolume =>
        "Free on {volume}",
        "Livre em {volume}";
    AppResultBeforeAfter =>
        "before {before}, after {after}",
        "antes {before}, depois {after}";
    AppResultNotMeasured =>
        "not measured",
        "não medido";
    AppResultHeld =>
        "Held in quarantine",
        "Guardado na quarentena";
    AppResultSkipped =>
        "Stayed where they were: {n}",
        "Ficaram onde estavam: {n}";
    AppResultSkippedOne =>
        "Stayed where it was: {n}",
        "Ficou onde estava: {n}";
    AppResultRefused =>
        "Not deleted, still in quarantine: {n}",
        "Não apagados, ainda na quarentena: {n}";
    AppResultRefusedOne =>
        "Not deleted, still in quarantine: {n}",
        "Não apagado, ainda na quarentena: {n}";
    AppResultPartly =>
        "Not deleted completely, part may be gone: {n}",
        "Não apagados por completo, parte pode ter sido apagada: {n}";
    AppResultPartlyOne =>
        "Not deleted completely, part may be gone: {n}",
        "Não apagado por completo, parte pode ter sido apagada: {n}";
    AppResultOpen =>
        "Open quarantine",
        "Abrir a quarentena";
    AppResultSeeSpace =>
        "See the space",
        "Ver o espaço";
    AppResultNewer =>
        "See the plan drafted since",
        "Ver o plano montado depois";
    AppResultFreeOn =>
        "free on {volume}",
        "livres em {volume}";
    AppResultRingMoved =>
        "Dashed in the outer ring: where it was. Filled in the inner ring: in the quarantine, still taking up the disk.",
        "Tracejado no anel de fora: onde estava. Cheio no anel de dentro: na quarentena, ainda ocupando o disco.";
    AppResultRingDeleted =>
        "Outlined in the outer ring: the place that was freed. It was deleted for good.",
        "Contornado no anel de fora: o lugar que ficou livre. Foi apagado de vez.";
    AppResultRingSome =>
        "Solid outline: freed, deleted for good. Dashed: now filled in the inner ring, in the quarantine.",
        "Contorno contínuo: liberado, apagado de vez. Tracejado: agora cheio no anel de dentro, na quarentena.";
    AppPlanNothingYet =>
        "Nothing has changed yet.",
        "Nada mudou ainda.";
}
