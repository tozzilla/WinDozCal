# Riconciliazione sicura delle serie Microsoft

Fonti: PRD §14, §21; `docs/CONTRACT.md`; ADR 007, 011, 013, 014, 020; revisione di Codex del 1 gen 2027. Stato: stage 1 fatto (1 gen 2027), stage 2 da autorizzare. Nelle versioni pubbliche l'account Microsoft non si può collegare (manca il client ID), quindi nessun utente è esposto: va risolto prima di attivarlo. Le correzioni si decidono dopo lo stage 2: qui ci sono i vincoli, non la soluzione.

## Problemi (letti nel codice; esiti in fondo a questa sezione)

- **P1. Il passato delle serie è sbagliato.** `reconcile_series` confronta regola e istanze solo in `[window_start, window_end)`, ma la serie locale si espande su tutto il passato: le occorrenze cancellate o spostate più di 30 giorni prima del primo sync possono comparire all'orario originale.
- **P2. Una EXDATE dedotta può diventare una cancellazione sul server.** Le EXDATE ricavate per differenza finiscono nella stessa regola di quelle decise dall'utente, e `delete_excluded_instances` le invia tutte come DELETE a ogni modifica della serie. Il push precede il pull (`sync/mod.rs:136-137`). Serve una EXDATE sbagliata, per esempio da una risposta incompleta, perché una modifica del titolo cancelli un'occorrenza vera.
- **P3. Le risposte incomplete passano in silenzio**: pagina senza `value` accettata, istanze non decodificabili scartate (`filter_map(parse_event)`), errore di espansione ignorato (`unwrap_or_default`), regola non convertibile ridotta a `None`. Una master non decodificabile è trattata come inesistente: finisce in `deletions` e porta con sé le eccezioni (`ON DELETE CASCADE`).
- **P3b. Un `@removed` elimina senza verifica**: se l'id non è tra gli upsert finisce direttamente in `deletions`, anche quando è una master assente dal cursore e ancora presente sul server. La cancellazione locale porta via anche le eccezioni.
- **P4. Le eccezioni fuori finestra si perdono**: `apply_sync_result` elimina ogni eccezione `synced` assente dalla risposta, senza guardarne la data (`sync_repo.rs:284-309`).
- **P5. Limite di 500 occorrenze** (`recurrence.rs:28`): vale anche per il calcolo delle EXDATE. Una serie giornaliera su un intervallo lungo verrebbe confrontata solo nella prima parte.
- **P6. La finestra non avanza**: inizio e fine si fissano al primo sync e si ricalcolano solo quando il cursore viene azzerato. Gli eventi nuovi oltre un anno dal primo sync non arrivano.

### Esito dello stage 1 (1 gen 2027, server simulato)

27 prove falliscono, cioè riproducono un difetto; ognuna diventa verde con una modifica temporanea mirata, poi tolta. I 152 test preesistenti passano.

| Problema | Esito | Con quale innesco |
|---|---|---|
| P1 | confermato, più grave del previsto: spostare la serie in un altro calendario riscrive il passato anche sul server | uso normale |
| P2, modifica del titolo | confermato | risposta incompleta ma formalmente valida, simulata |
| P2, spostamento della serie | confermato: riunione persa in entrambi i calendari | occorrenza spostata oltre il bordo della finestra, se `/instances` filtra per orario attuale |
| P3 (master, istanza, pagina, regola, delta) | confermato; l'errore 500 sulla seconda pagina è già gestito bene | risposta malformata |
| P3b | confermato nel codice | per una master non si sa se possa accadere; per un evento oltre la finestra, se la delta manda `@removed` fuori intervallo |
| P4 | confermato, anche per le cancellazioni dell'utente nel passato e dopo un cursore scaduto | uso normale |
| P5 | smentito con la finestra attuale; torna se si allunga il confronto | nessuno |
| P6 | confermato | passa il tempo |
| Nuovo: fuso sconosciuto ridotto a UTC | confermato: dopo il cambio d'ora le occorrenze spariscono | fuso personalizzato |
| Nuovo: create interrotta da un 429 | confermato: serie doppia sul server | limite di richieste |
| Nuovo: update interrotto da un 429 | confermato: serie in errore | limite di richieste, se Graph risponde 412 |
| Nuovo: istanze confrontate sull'orario attuale e non su `originalStart` | confermato nel codice | occorrenza spostata sull'orario di una cancellata, se Exchange lo consente |

Non provato: errore di espansione ignorato (`unwrap_or_default`, parte di P3).

Priorità rivista: prima ciò che perde dati con l'uso normale (P1 nello spostamento, P2 nello spostamento, P4, create interrotta), poi P2 e P3 con risposte anomale, poi P6.

## Strada da verificare

Graph v1.0 documenta `cancelledOccurrences` ed `exceptionOccurrences` sulla master ([Get event](https://learn.microsoft.com/en-us/graph/api/event-get?view=graph-rest-1.0), letta il 1 gen 2027):
`GET /me/events/{id}?$select=...,exceptionOccurrences,cancelledOccurrences&$expand=exceptionOccurrences`. Le cancellazioni sarebbero dichiarate dal server invece che dedotte, e coprirebbero P1, P5 e parte di P2.

Non documentati, da provare: formato e fuso della data in `occurrenceId` (negli esempi `OID.<id>.AAAA-MM-GG`), presenza di `originalStart` nelle eccezioni espanse, limiti di numero o di intervallo, account Outlook.com personali, calendari condivisi.

## Vincoli per qualsiasi soluzione

- Solo una cancellazione chiesta dall'utente autorizza una DELETE sul server. Nella create di una serie spostata (ADR 020) valgono solo le EXDATE di provenienza certa: una serie Microsoft importata può averne di dedotte, e spostarla cancellerebbe occorrenze valide nella copia.
- Solo un 404 significa "serie inesistente". Ogni altro dato mancante o non convertibile fa fallire la riconciliazione e lascia cursore e righe locali come sono.
- Una lettura parziale non elimina né eccezioni né EXDATE fuori dall'intervallo letto.
- Le serie già importate vanno riparate anche se non sono più nel cursore o hanno una modifica locale in attesa.

Emersi dallo stage 1:

- Nella create di una serie spostata non basta scartare le EXDATE dedotte: rinascerebbero le riunioni davvero cancellate. Servono cancellazioni dichiarate o verificate sul server.
- Una EXDATE dell'utente viene riscritta dal pull: un eventuale segno di provenienza deve sopravvivergli.
- Il confronto su `originalStart` va corretto a parte.

## Stage

Dopo la release 0.9.0, su un ramo e un worktree propri: i test dello stage 1 falliscono apposta e non devono stare dove girano quelli della 0.9.0.

1. **Prove sul server simulato**, che qui filtra le istanze secondo l'intervallo richiesto. Un test per P1 (serie con almeno un'occorrenza nella finestra; nel passato una normale, una cancellata, una spostata; secondo pull), P2 (una modifica del titolo non genera DELETE per le occorrenze dedotte), anche spostando in un altro calendario Microsoft una serie con EXDATE dedotte, P3 (risposta 200 malformata, seconda pagina in errore), P3b (database già popolato, master fuori dal cursore ma ancora recuperabile, modifiche in attesa conservate), P4, P5 e P6. I test che falliscono non si committano da soli: entrano insieme alla correzione.
2. **Prova su Graph reale**, in sola lettura, con un account e una serie indicati dal proprietario e solo con il suo consenso: risposte alle voci "non documentati". Nessun contenuto degli eventi nei log o nel repository. Domande aggiunte dallo stage 1: la delta manda `@removed` per elementi fuori intervallo? `/instances` filtra per orario attuale? Quali nomi di fuso compaiono? Con scritture su una serie di prova, da autorizzare a parte: una PATCH della master conserva eccezioni e cancellazioni? Exchange permette di spostare un'occorrenza sul giorno di una cancellata?
3. **Decisione**: aggiornare ADR 014 (o nuovo ADR) e questo piano con la soluzione, la migrazione dei dati esistenti e gli stage di implementazione. Nuova revisione e nuova approvazione prima di scrivere codice.

P2 e P3 possono avere una correzione anticipata, indipendente dallo stage 2, se lo stage 1 li conferma: si propone a parte.

## Registro

- 1 gen 2027: nato dalla revisione di Codex sulla prima bozza di `promemoria-rotella.md`, che proponeva di estendere il confronto al passato delle serie. Proposta ritirata: con P4 e P5 avrebbe cancellato eccezioni valide e perso cancellazioni recenti.
- 1 gen 2027 (2): seconda revisione di Codex: approva l'indagine con modifiche. Recepiti P3b e il limite sulle EXDATE delle serie spostate.
- 1 gen 2027 (3): advisor: approvabile; recepito l'ordine rispetto alla 0.9.0.
- 1 gen 2027 (4): stage 1 eseguito sul ramo locale `microsoft-serie` (commit `f60720e`, non pubblicato; il worktree è stato rimosso): `providers/microsoft/series_probes.rs` e `series_probes/data_loss.rs`. 186 test: 159 passati, 27 prove fallite di proposito. Nessun cambiamento al comportamento dell'app.

## Chiusura (1 gen 2027)

- Fatto: stage 1 (ramo locale `microsoft-serie`, commit `f60720e`); build ARM64 sperimentale aggiunta alla 0.9.0 (ADR 028, commit `ec1489c`).
- Bloccato: lo stage 2 aspetta dal proprietario la registrazione dell'app su Microsoft Entra (client ID) e un account di prova con una serie creata apposta. Il client ID non va in `.env.local` prima delle correzioni: la build di release lo leggerebbe e attiverebbe Microsoft per tutti.
- Prossimo passo: stage 2 in sola lettura con `Calendars.Read`, poi scelta della correzione in un piano a parte.
- Ambiente: aggiunti a Build Tools 2022 gli strumenti C++ ARM64 e Clang, e il target Rust `aarch64-pc-windows-msvc`.
- Altri seguiti: prova della ARM64 su un PC vero; PR winget #490535 in revisione (pacchetto fermo alla 0.6.0); issue #2 aperta per il punto 5.
