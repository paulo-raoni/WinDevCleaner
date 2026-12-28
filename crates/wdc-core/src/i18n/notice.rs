//! The notices of the app: announcements, lasting messages and screens that changed.

messages! {
    NoticeAnnounce =>
        "The agent {client} waits for your answer ({time})",
        "O agente {client} espera sua resposta ({time})";
    NoticeAnnounceYou =>
        "Your request waits for your answer ({time})",
        "Seu pedido espera sua resposta ({time})";
    NoticeOpenPlan =>
        "Review",
        "Revisar";
    NoticeYou =>
        "You",
        "Você";
    NoticeByYou =>
        "you",
        "você";
    NoticeTheAgent =>
        "The agent {client}",
        "O agente {client}";
    NoticeByAgent =>
        "the agent {client}",
        "o agente {client}";
    NoticeAsked =>
        "{who} asked: {act}.",
        "{who} pediu: {act}.";
    NoticeAskedPlan =>
        "{who} asked to apply plan {hash}.",
        "{who} pediu para aplicar o plano {hash}.";
    NoticeExpired =>
        "No answer in time: nothing was changed.",
        "Sem resposta a tempo: nada foi alterado.";
    NoticeWithdrawn =>
        "Withdrawn because the agent was disconnected: nothing was changed.",
        "Retirado porque o agente foi desconectado: nada foi alterado.";
    NoticeRejected =>
        "You rejected it: nothing was changed.",
        "Você recusou: nada foi alterado.";
    NoticeHelloStillOpen =>
        "If a Windows Hello window is still open, you can close it: its answer is not used.",
        "Se uma janela do Windows Hello ainda estiver aberta, você pode fechá-la: a resposta dela não é usada.";
    NoticeRefused =>
        "Refused: {why} Nothing was changed.",
        "Negado: {why} Nada foi alterado.";
    NoticeBusy =>
        "Refused: another request was already waiting. Nothing was changed.",
        "Negado: já havia outro pedido esperando. Nada foi alterado.";
    NoticeNotFound =>
        "Refused: the plan was not found or could not be read. Nothing was changed.",
        "Negado: o plano não foi encontrado ou não pôde ser lido. Nada foi alterado.";
    NoticeFailed =>
        "It failed: {why} Nothing was changed.",
        "Falhou: {why} Nada foi alterado.";
    NoticeChanged =>
        "While you were deciding, other screens changed: {list}.",
        "Enquanto você decidia, outras telas mudaram: {list}.";
    NoticeDismiss =>
        "Dismiss",
        "Dispensar";
    NoticeMore =>
        "({n} more)",
        "(mais {n})";
}
