# Promemoria predefinito e rotella nel Mese (0.9.0)

Fonti: issue #2 su GitHub, punti 2 e 3; PRD §5, §18, §28, §34; `docs/CONTRACT.md`; ADR 006, 018, 026. Stato: approvato ed eseguito il 1 gen 2027, rilasciato con la 0.9.0. La parte Microsoft della prima bozza è in `../microsoft-riconciliazione-serie.md`.

## Obiettivo

1. Un promemoria predefinito che si applica da solo ai nuovi eventi con orario.
2. La rotella nella vista Mese porta al mese precedente o successivo.

## Stato attuale (letto nel codice, 1 gen 2027)

- La UI crea eventi nuovi in due soli punti, entrambi senza promemoria: l'editor (`emptyDraft`, `src/events/draft.ts:73`) e Quick Add (`src/events/QuickAdd.tsx:64`). `move_event`, `split_series` e `update_occurrence` ricevono i promemoria dal chiamante.
- `emptyDraft` è usato anche da `eventToDraft` (eventi esistenti), che poi sostituisce i promemoria. "Altre opzioni" di Quick Add applica `preset.allDay` dopo `emptyDraft`.
- `usePreferences` restituisce i default finché il backend non risponde, e l'editor inizializza la bozza una volta sola per apertura.
- La sezione Notifications delle Impostazioni mostra solo "non implementato".
- Un evento tutto il giorno creato nell'app inizia a mezzanotte locale: 15 minuti prima sono le 23:45 della sera precedente.
- Lo scheduler controlla ogni 30 secondi e mostra un promemoria solo se è scaduto da non più di 600 secondi e l'evento non è finito: per un evento creato 5 minuti prima dell'inizio, un promemoria di 30 minuti non scatta.
- `MonthView` non gestisce la rotella e `CalendarRendererProps` non ha un modo per chiedere di cambiare periodo. `addMonths` riduce il giorno all'ultimo del mese (31 gen → 28 feb → 28 mar), come già con frecce e tastiera.

## Decisioni

- **D1. Campo `default_reminder: number | null` in `Settings`**: `null` (default, nessuno), 5, 10, 15, 30 minuti, cioè i valori chiesti nell'issue. Facoltativo nel JSON in ingresso, validato da `update_settings`, chiave in `app_settings` senza migrazione. Un valore salvato non valido torna `null` senza azzerare le altre preferenze. Chi aggiorna non vede cambiare nulla.
- **D2. Sta in Impostazioni › Notifiche**, prima voce della sezione, con la nota che vale per i nuovi eventi con orario. Estende ADR 018 ("Notifications resta senza voci") e il PRD §34: si dichiara in ADR 027.
- **D3. Solo eventi nuovi, tipo `popup`, applicato dal frontend**, come `default_duration`: il backend non aggiunge mai promemoria da sé. Eventi esistenti, spostati, divisi o arrivati dal sync non cambiano.
- **D4. Non si applica agli eventi tutto il giorno**, perché scatterebbe la sera prima. Un promemoria a mano resta possibile.
- **Conseguenza di D1-D3, da scrivere in ADR 027**: il promemoria predefinito si salva sull'evento e parte verso Microsoft, Google e CalDAV come uno messo a mano, quindi può suonare anche sugli altri dispositivi dell'utente.
- **D5. Funzione unica** `defaultReminders(allDay, minutes): NewReminder[]` in `draft.ts`, chiamata da editor e Quick Add dopo aver determinato `allDay` definitivo, quindi anche con `preset.allDay`. `emptyDraft` ed `eventToDraft` non la chiamano.
- **D6. Promemoria toccati a mano**: nell'editor di un evento nuovo, finché l'utente non modifica l'elenco, "Tutto il giorno" toglie il predefinito e il ritorno all'orario lo rimette. Dopo una modifica (anche la rimozione dell'unico promemoria) l'elenco non si tocca più. Lo stato si azzera a ogni apertura.
- **D7. Impostazioni non ancora caricate**: la bozza di un evento nuovo si inizializza quando `useSettings` ha risposto, con successo o errore; in Quick Add "Crea" resta disabilitato fino ad allora. In caso di errore valgono i default, come oggi. L'effetto che inizializza la bozza dipende dallo stato della query e segna `initialised` solo dopo l'attesa; intanto l'editor mostra il riquadro di caricamento già usato per gli eventi esistenti, che si può chiudere. Verificare i nuovi tentativi della query: con quelli predefiniti un errore IPC la terrebbe in attesa per secondi.
- **D8. Rotella: il renderer chiede, `CalendarSurface` decide.** Nuova prop `onNavigate(direction: 1 | -1)` in `CalendarRendererProps`, collegata a `renderer.navigate`. Giù = mese successivo. Solo vista Mese: le altre usano la rotella per scorrere.
- **D9. Logica pura in `src/calendar/monthWheel.ts`**, con il tempo passato come argomento. Delta normalizzato in pixel secondo `deltaMode`; ignorati `Ctrl` (zoom), `Shift` e i gesti prevalentemente orizzontali. Regole:
  1. si accumula il delta; al raggiungimento di 100 si cambia un mese e l'accumulo si azzera;
  2. per 250 ms dall'ultimo cambio nessun evento cambia mese né si accumula, ma ogni evento verticale valido aggiorna comunque l'ora dell'ultimo evento. Questo blocco prevale sulla regola 4: uno scatto 220 ms dopo un cambio non conta;
  3. passati i 250 ms, se gli eventi non si sono interrotti, conta solo un evento che da solo vale almeno 100 (scatto di rotella): la coda d'inerzia del touchpad, a delta piccoli, non cambia altri mesi;
  4. fuori dal blocco, una pausa di 200 ms dall'ultimo evento riporta allo stato iniziale; il cambio di verso azzera l'accumulo ma non toglie il blocco.
  100, 250 e 200 sono valori iniziali: il delta di uno scatto vero dipende dalle impostazioni di Windows e forse dallo zoom, e non è ancora stato misurato. Si fissano con la misura dello stage 4. Limite accettato: un colpo molto energico sul touchpad può cambiare più di un mese.

## Stage

1. **Contratto e ADR**: ADR 027 (promemoria predefinito e rotella), `docs/CONTRACT.md` (`Settings`, limiti), rimando in ADR 018.
2. **Backend**: `models.rs`, `db/repo.rs`. Test in `db/tests.rs`: andata e ritorno; valore fuori elenco rifiutato; valore salvato non valido letto come `null` con le altre preferenze intatte; JSON senza il campo accettato.
3. **Frontend promemoria**: `types/index.ts`, `settings/NotificationsSettings.tsx` (nuovo), `SettingsPage.tsx`, `draft.ts`, `EventEditor.tsx`, `QuickAdd.tsx`, cinque dizionari. Test: evento nuovo con predefinito; evento esistente invariato; "Tutto il giorno" con elenco intatto e con elenco modificato; rimozione dell'unico promemoria e nuova apertura; Quick Add con orario, senza orario e via "Altre opzioni"; editor aperto prima che le impostazioni arrivino, con risposta, con errore e con chiusura durante l'attesa.
4. **Rotella**. Prima la misura: il proprietario fa tre scatti di rotella e un gesto di touchpad nell'app di sviluppo, e si registrano solo `deltaY`, `deltaMode` e `timeStamp`; da lì le soglie e i casi di test. Gli eventi sintetici via CDP non bastano, perché portano il delta che si decide di dare. Poi: `monthWheel.ts` con test sulle quattro regole, sullo scatto a 220 ms, sull'inerzia che attraversa il blocco, su `deltaMode` in righe e pagine, `Ctrl`, `Shift` e orizzontale; `types.ts`, `MonthView.tsx`, `CalendarSurface.tsx`; i quattro montaggi in `TimeGrid.test.tsx`, che costruiscono le props a mano; un test che mostri il cambio di mese attraverso `CalendarSurface`.
5. **Verifica nell'app vera** (profilo `app.windozcal.devtest`, CDP): impostazione salvata e riletta; evento nuovo, Quick Add e tutto il giorno; una notifica vera che scatta; rotella con eventi sintetici. Mouse e touchpad veri li riprova il proprietario prima della release.
6. **Chiusura**: typecheck, vitest, `cargo fmt --check`, clippy `-D warnings`, cargo test; README, `.agent/README.md`, registro. Push, release 0.9.0 e commento sull'issue #2: solo con autorizzazione esplicita.

Gli stage 2-3 e 4 sono indipendenti dopo lo stage 1. La 0.9.0 esce prima di cominciare `microsoft-riconciliazione-serie.md`, che lavora su un ramo proprio: i suoi test falliscono apposta e bloccherebbero lo stage 6.

## Fuori perimetro

- Promemoria predefinito per calendario, multipli, via email o con orario dedicato per gli eventi tutto il giorno.
- Modifiche allo scheduler dei promemoria.
- Punto 5 dell'issue #2: chiesto uno screenshot all'autore, non ancora arrivato.

## Registro

- 1 gen 2027: prima bozza dopo la lettura del codice, con anche la parte Microsoft.
- 1 gen 2027 (2): revisione di Codex (sola lettura): promemoria e rotella approvabili con modifiche, parte Microsoft respinta. Recepiti qui: momento in cui si calcola `allDay`, impostazioni non ancora caricate, stato "toccato a mano", regole esplicite della rotella, test di `TimeGrid`, descrizione esatta dello scheduler. Microsoft spostata in un piano a parte.
- 1 gen 2027 (3): seconda revisione di Codex: approva con modifiche. Recepite: precedenza tra blocco e pausa nella rotella, inizializzazione dell'editor in attesa delle impostazioni.
- 1 gen 2027 (4): advisor: approvabile con modifiche. Recepite: misura della rotella prima del codice, ordine rispetto al piano Microsoft, promemoria inviati ai provider, tentativi della query. Queste ultime modifiche non sono state riviste di nuovo da Codex.
- 1 gen 2027 (5): approvato dal proprietario. Stage 1-3 fatti. Stage 4 scritto prima della misura, con i valori iniziali. Nell'app vera (profilo devtest, calendario locale): impostazione salvata e riletta; promemoria presente da Quick Add e da "Altre opzioni", assente sull'evento di tutto il giorno; "Tutto il giorno" lo toglie e lo rimette; notifica registrata in `fired_reminders` a 5 minuti dall'evento; rotella sintetica in Mese (scatti, verso, inerzia) e Settimana ferma. Eventi di prova cancellati. `useSettings` non ritenta più dopo un errore.
- Trovato e non corretto: Quick Add con "domani"/"oggi" senza orario (seguito in `.agent/README.md`).
- File toccati: `src-tauri/src/{models.rs,db/repo.rs,db/tests.rs}`, `src/types/index.ts`, `src/providers/queries.ts`, `src/events/{draft.ts,EventEditor.tsx,QuickAdd.tsx}`, `src/settings/{NotificationsSettings,SettingsPage}.tsx`, `src/calendar/{monthWheel.ts,types.ts,MonthView.tsx}`, `src/components/CalendarSurface.tsx`, cinque `src/i18n/*/settings.ts`, i test relativi, `docs/CONTRACT.md`, ADR 018 e 027, `README.md`.
- 1 gen 2027 (6): il proprietario ha provato la rotella nell'app vera: "va bene", un mese per scatto e uno per gesto. Le soglie restano 100 px, 250 ms, 200 ms. La registrazione dei delta non è riuscita, quindi non ci sono tracce reali tra i casi di test.
- 1 gen 2027 (7): il proprietario autorizza correzione di Quick Add, commit, push, release 0.9.0 e commento sull'issue #2. Quick Add corretto in `src/utils/quickAdd.ts`: un giorno relativo senza orario è di tutto il giorno a qualunque ora.
