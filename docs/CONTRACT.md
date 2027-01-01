# Contratto condiviso di scaffolding (fonte: PRD.md, 6 ott 2026)

Documento di coordinamento tra frontend (`src/`) e backend (`src-tauri/`). Il PRD resta la fonte primaria: questo file ne deriva i confini tecnici e non può contraddirlo.

## Layering (PRD §47)

```
Calendar UI (src/components, src/calendar, ...)
  -> Calendar Service (src/providers/calendarService.ts, unico punto che chiama invoke())
  -> Tauri IPC commands (src-tauri/src/commands.rs)
  -> SQLite (src-tauri/src/db)
  -> Sync Engine (src-tauri/src/sync)
  -> Provider Adapters (src-tauri/src/providers/{google,microsoft,caldav})
```

Regole: nessun import di provider o di `@tauri-apps/api` in `src/components` o `src/calendar`; la UI legge solo da SQLite via IPC, mai dalle API remote. `src/providers/` nel frontend contiene SOLO il client IPC (Calendar Service), non logica Google/Microsoft.

## Entità (PRD §12 + §23), nomi campo identici in Rust (snake_case, serde) e TypeScript (snake_case, per evitare mapping)

- `Account`: id, provider (`"local" | "google" | "microsoft" | "caldav"`), name, email (stringa vuota per `local`; nome utente per `caldav`), sync_status, last_sync, server_url (URL del server CalDAV, `null` per gli altri provider; migrazione 012, ADR 023)
- `Calendar`: id, account_id, remote_id, name, color, visible, read_only
- `Event`: id, calendar_id, remote_id, title, description, location, conference_url, start, end, timezone, all_day, recurrence_rule, status, etag, updated_at, sync_status, local_updated_at, remote_updated_at, series_id, original_start (eccezioni, ADR 013), color, icon, pattern (aspetto, ADR 017)
- `Attendee`: id, event_id, email, name (nullable), status (`"needs_action" | "accepted" | "declined" | "tentative"`)
- `Reminder`: id, event_id, minutes_before, type (`"popup" | "email"`)
- `SyncState`: account_id, calendar_id, cursor (sync token / delta link / CalDAV sync-token), updated_at

Valori:
- `Event.sync_status`: `"synced" | "pending_create" | "pending_update" | "pending_delete" | "error"` (PRD §21)
- `Event.status` (disponibilità, PRD §7): `"busy" | "free"`
- `start`/`end`: stringhe ISO 8601 con offset; `timezone`: nome IANA dell'evento (PRD §30)
- id locali: UUID v4 stringa
- `NewEvent` = `Event` senza id, remote_id, etag, updated_at, sync_status, local_updated_at, remote_updated_at
- campi opzionali (remote_id, description, location, recurrence_rule, etag, timestamp, `Account.last_sync`, `SyncState.cursor`): `Option<String>` in Rust, `string | null` in TS
- `conference_url` (nullable): link della videoconferenza (Meet, Teams, Zoom, Webex; PRD §7, §29). Campo in più rispetto a §12, vedi ADR 010
- `EventDetail` = `{ event: Event, attendees: Attendee[], reminders: Reminder[], sync_error: string | null }`; `sync_error` solo con `sync_status = error`: messaggio del provider che ha rifiutato la modifica, senza contenuto dell'evento (ADR 021)
- `NewAttendee` = `{ email, name }` (status iniziale `needs_action`); `NewReminder` = `{ minutes_before, type }`
- `list_events` e `search_events` restituiscono solo `Event` (niente partecipanti/promemoria: restano leggeri); il dettaglio si legge con `get_event`
- Su calendari `local` partecipanti e promemoria si salvano ma non si invia alcun invito
- Validazione (uguale su frontend e backend): email `x@y.z` senza duplicati case-insensitive nello stesso evento; `minutes_before` intero 0..40320; `conference_url` solo http/https
- In `update_event` un partecipante già presente (stessa email, case-insensitive) conserva il proprio `status`; solo i nuovi partono da `needs_action`

## CalendarProvider (PRD §16) — trait Rust async

```
authenticate() / disconnect()
get_calendars() -> Vec<RemoteCalendar>
sync_events(calendar, cursor: Option<String>) -> SyncResult { upserts, deletions, next_cursor, reconciled_series, full_snapshot }
create_event(calendar, event) / update_event(calendar, event) / delete_event(calendar, event)
get_sync_state()
```

Implementazioni: `GoogleProvider`, `MicrosoftProvider`, `CalDavProvider` (ADR 023), `LocalProvider` (no-op).

`full_snapshot = true` (25 nov 2026, piano `i18n-caldav`): gli `upserts` sono tutti gli eventi del calendario; le righe `synced` assenti si cancellano, una `pending_update` assente diventa conflitto, le `pending_create` restano. Lo imposta solo il full sync CalDAV.

## Comandi IPC (nomi esatti)

| Comando | Argomenti | Ritorno |
|---|---|---|
| `list_accounts` | — | `Account[]` |
| `list_calendars` | — | `Calendar[]` |
| `set_calendar_visibility` | `calendarId, visible` | `void` |
| `set_calendar_color` | `calendarId, color` (`#RRGGBB`) | `void`: colore locale, anche per i calendari remoti (ADR 017) |
| `list_events` | `rangeStart, rangeEnd` (ISO) | `Event[]` (solo calendari visibili) |
| `get_event` | `eventId` | `EventDetail` |
| `create_event` | `event: NewEvent, attendees: NewAttendee[], reminders: NewReminder[]` | `EventDetail` (sync_status=pending_create, `synced` su calendari local) |
| `update_event` | `event: Event, attendees: NewAttendee[], reminders: NewReminder[]` | `EventDetail` (pending_update, `synced` su local); gli array sostituiscono interamente quelli esistenti |
| `move_event` | `eventId, event: NewEvent, attendees: NewAttendee[], reminders: NewReminder[]` | `EventDetail` della copia nel calendario `event.calendar_id`, con id nuovo (ADR 020). Copia e cancellazione dell'originale in una transazione; un originale remoto resta `pending_delete` finché la copia non è sul server. Serie: si sposta con le eccezioni vive, quelle cancellate diventano `EXDATE`. Errore `invalid_input` per: eccezioni, stesso calendario, calendario di sola lettura, partecipanti da un calendario remoto o verso Microsoft o CalDAV (ADR 023), link di videoconferenza verso Google, ricorrenza non esprimibile su Microsoft. `update_event` continua a ignorare `calendar_id` |
| `delete_event` | `eventId` | `void` (pending_delete) |
| `failed_events` | — | `Event[]` con `sync_status = error`, dal più recente (ADR 021) |
| `retry_failed_events` | `eventId?` | `number`: rimette in coda l'operazione rifiutata (`failed_op`; per le righe precedenti alla migrazione 011 `pending_create` senza `remote_id`, altrimenti `pending_update`) di un evento o di tutti, e chiede un sync |
| `discard_failed_event` | `eventId` | `void`: rinuncia alla modifica rifiutata. Creazione: la riga locale si cancella e l'originale di uno spostamento torna `synced`; modifica o cancellazione: riga `synced` senza etag e cursore del calendario azzerato (full sync). Errore `invalid_input` se l'evento non è in `error` |
| `search_events` | `query` | `Event[]`: titolo, descrizione, luogo e partecipanti (email e nome), solo calendari visibili, max 200, dal più recente; le serie compaiono una volta (non espanse) |
| `sync_now` | `accountId?` | `void` |
| `open_log_folder` | — | `void` |
| `create_local_account` | `name` | `Account` (provider=local) + calendario di default nella lingua dell'interfaccia ("Personale", "Personal"…, ADR 022) |
| `create_calendar` | `accountId, name, color` | `Calendar` (ammesso solo su account `local`) |

Argomenti in camelCase lato JS (convenzione Tauri 2), snake_case lato Rust.

## Modalità locale (richiesta del proprietario, 6 ott 2026)

L'app deve funzionare senza alcun account esterno. Un account `local` ("Questo computer") vive solo in SQLite:
- gli eventi dei calendari locali nascono e restano `sync_status = "synced"`: non entrano mai nella coda di sync;
- il Sync Engine salta gli account `local`; `LocalProvider` implementa `CalendarProvider` come no-op;
- nessuna credenziale, nessun accesso di rete;
- si possono aggiungere account esterni in seguito, e un account locale può convivere con loro.

## Account esterni (Fase 2, stage 3, ADR 014; Google: Fase 1, stage 3, ADR 019)

| Comando | Argomenti | Ritorno |
|---|---|---|
| `connect_microsoft` | — | `Account` (provider=microsoft): consenso nel browser di sistema (PKCE, redirect loopback), profilo da Graph; se esiste già un account Microsoft con la stessa email ne rinnova le credenziali. Primo sync in background |
| `provider_availability` | — | `{ google: boolean, microsoft: boolean }`: provider con client OAuth in questa build; la UI mostra solo i loro pulsanti |
| `connect_google` | — | `Account` (provider=google): consenso nel browser di sistema (PKCE, redirect loopback su 127.0.0.1), profilo da userinfo; se esiste già un account Google con la stessa email ne rinnova le credenziali. Primo sync in background |
| `reconnect_account` | `accountId` | `Account`: nuovo consenso per un account `auth_required`; errore `invalid_input` se si accede con un'altra email |
| `connect_caldav` | `serverUrl, username, password` | `Account` (provider=caldav, ADR 023): verifica URL e credenziali con il discovery, salva la password solo in Credential Manager; identità = `server_url` normalizzato + nome utente (confronto esatto): se esiste la rinnova. HTTP in chiaro solo verso `localhost` o IP letterali privati/loopback/link-local; certificati non validi rifiutati. Primo sync in background |
| `update_caldav_password` | `accountId, password` | `Account`: nuova password per un account CalDAV (`auth_required`), verificata prima di salvarla |
| `disconnect_account` | `accountId` | `void`: cancella credenziali e dati locali dell'account (calendari, eventi, cursori); nulla sul server. Errore `invalid_input` per l'account `local` |

- Errore `configuration` (`{ code: "configuration" }`) se la build non ha il client ID Microsoft (`WINDOZCAL_MS_CLIENT_ID`) o il client Google (`WINDOZCAL_GOOGLE_CLIENT_ID` e `WINDOZCAL_GOOGLE_CLIENT_SECRET`), iniettati in build o letti a runtime: la UI mostra il messaggio
- `reconnect_account` vale per Microsoft e Google
- `Account.sync_status`: `idle | syncing | error | auth_required`; la UI segnala `auth_required` ed `error` nella sidebar e offre "Riconnetti" in Impostazioni > Accounts
- evento backend -> frontend `sync-finished` (nessun payload) a fine di ogni ciclo del Sync Engine: il frontend rilegge da SQLite (invalida le query)
- calendari remoti: nome e `read_only` vengono dal server, colore e visibilità scelti dall'utente non vengono sovrascritti

## Aggiornamenti (Fase 2, stage 4, ADR 015)

| Comando | Argomenti | Ritorno |
|---|---|---|
| `check_update` | — | `UpdateInfo \| null` = `{ version, current_version, notes }`; `null` se l'app è già aggiornata |
| `install_update` | — | `void`: scarica, verifica la firma e installa (`passive`); l'app si chiude e riparte |

La versione installata si legge con `getVersion()` di `@tauri-apps/api/app`, solo in `tauriCalendarService`.

## Aspetto degli eventi (ADR 017)

- `Event.color` (`#RRGGBB` o `null` = colore del calendario), `Event.icon` (`video`, `phone`, `users`, `briefcase`, `plane`, `car`, `utensils`, `coffee`, `dumbbell`, `heart-pulse`, `cake`, `graduation-cap`, `flag`, `home`, `shopping-cart`, `music` o `null`), `Event.pattern` (`dots`, `grid`, `lines` o `null`); presenti anche in `NewEvent`. Valori fuori da questi insiemi: errore `invalid_input`
- metadati locali: il pull dal provider non li sovrascrive, il push non li invia

## Ricorrenze (stage 5, 7 ott 2026)

- `recurrence_rule` contiene righe RFC 5545 separate da `
`: una `RRULE:...` ed eventuali `EXDATE:...` (istanti UTC `YYYYMMDDTHHMMSSZ`, o `YYYYMMDD` per eventi all-day). Il backend accetta anche una regola senza prefisso (`FREQ=...`, formato scritto dalle versioni 0.1-0.2) e la tratta come `RRULE:`
- `list_events` espande le serie nel range richiesto: ogni occorrenza è un `Event` con `id` = id della serie, `start`/`end` dell'occorrenza e il nuovo campo `occurrence_start` (inizio originale dell'occorrenza, ISO con offset). Per gli eventi non ricorrenti `occurrence_start` è `null`. Chiave univoca lato UI: `id` + `occurrence_start`. Massimo 500 occorrenze per serie per richiesta
- `get_event`, `update_event`, `delete_event` agiscono sulla serie intera. `update_event` va chiamato con i dati della serie (da `get_event`), mai con quelli di un'occorrenza espansa
- nuovo comando `delete_occurrence(eventId, occurrenceStart) -> void`: aggiunge una `EXDATE`; su eventi remoti synced porta la serie a `pending_update`
- eccezioni (Fase 2, ADR 013): un'occorrenza modificata è un `Event` non ricorrente con `series_id` (id della serie) e `original_start` (inizio originale dell'occorrenza, ISO); per gli altri eventi entrambi `null`. `list_events` non restituisce l'occorrenza espansa sostituita da un'eccezione, ma l'eccezione nella sua posizione. `NewEvent` non contiene `series_id` né `original_start` (li governa il backend)
- `update_occurrence(seriesId, occurrenceStart, event: NewEvent, attendees, reminders) -> EventDetail`: "solo questo evento"; crea l'eccezione o aggiorna quella esistente per la stessa occorrenza (confronto sull'istante). L'eccezione resta nel calendario della serie, `recurrence_rule` ignorata. Errore `invalid_input` se `occurrenceStart` non è un'occorrenza della serie
- `split_series(seriesId, occurrenceStart, event: NewEvent, attendees, reminders) -> EventDetail`: "questo e i successivi"; la serie termina prima dell'occorrenza (`UNTIL` in UTC, oppure `COUNT` ripartito tra le due serie) e ne nasce una nuova con i dati di `event`, che restituisce. EXDATE successive alla nuova serie, eccezioni successive rimosse. Sulla prima occorrenza equivale a `update_event` sulla serie
- `truncate_series(seriesId, occurrenceStart) -> void`: "questo e i successivi" in cancellazione (dalla prima occorrenza cancella la serie)
- `delete_occurrence` rimuove anche l'eventuale eccezione dell'occorrenza; `update_event` su un'eccezione la modifica da sola; `update_event` sulla serie rimuove le eccezioni se cambiano `start`, `end`, `timezone`, `all_day` o la RRULE; `delete_event` sulla serie rimuove le sue eccezioni
- UI: le occorrenze espanse e le eccezioni chiedono la portata (solo questo / questo e i successivi / tutta la serie) al salvataggio, alla cancellazione e, per le occorrenze espanse, al drag & drop; le eccezioni si trascinano come eventi singoli
- il "Next event" del tray e i promemoria usano le occorrenze espanse

## Promemoria e notifiche (stage 7, 7 ott 2026)

- il backend controlla ogni 30 secondi i promemoria `popup` in scadenza (inizio occorrenza − `minutes_before`) dei calendari visibili e mostra una notifica nativa: titolo dell'evento, "in N minutes" / "now", orario `HH:MM–HH:MM`, e il nome del servizio se c'è `conference_url` (Meet, Teams, Zoom, Webex)
- ogni promemoria scatta una sola volta per occorrenza (tabella `fired_reminders`); promemoria scaduti da più di 10 minuti all'avvio non vengono mostrati
- pulsante Join nella notifica: solo se l'API di notifica di Windows lo consente dal backend; altrimenti la notifica rimanda all'app e "Join meeting" resta nell'editor. Il clic sulla notifica, se supportato, emette `tray-open-event`
- i promemoria `email` non generano notifiche locali (sono del provider)

## System tray e impostazioni generali (anticipo dello stage 7, 6 ott 2026)

Comandi:

| Comando | Argomenti | Ritorno |
|---|---|---|
| `get_settings` | — | `Settings` |
| `update_settings` | `settings: Settings` | `Settings` (applica subito: registra/rimuove l'avvio automatico) |
| `system_time_format` | — | `"12h" \| "24h"` (formato dell'ora breve di Windows) |

`Settings` = `{ start_on_login: boolean, start_minimized: boolean, close_to_tray: boolean, week_start: 0 | 1, work_start: number, work_end: number, default_duration: number, default_calendar_id: string | null, language: "system" | "it" | "en" | "es" | "fr" | "de", show_week_numbers: boolean, holiday_country: string | null, show_moon_phases: boolean, time_format: "system" | "12h" | "24h", default_reminder: number | null }`; default `false`, `false`, `true`, `1` (lunedì), `540`, `1080` (09:00-18:00), `60`, `null`, `"system"`, `true`, `null`, `false`, `"system"`, `null`. Salvate in SQLite (tabella chiave/valore), mai credenziali.

Limiti (11 ott 2026, ADR 018), validati da `update_settings` prima di scrivere: `week_start` 0 = domenica o 1 = lunedì; `work_start`/`work_end` in minuti dalla mezzanotte, multipli di 30, `work_start < work_end <= 1440`; `default_duration` tra 15, 30, 45, 60, 90, 120; `default_calendar_id` deve esistere e non essere di sola lettura. `get_settings` restituisce `null` se il calendario predefinito è stato rimosso o è diventato di sola lettura. L'avvio automatico di Windows si tocca solo se `start_on_login` cambia.

Settimana, festività, fasi lunari (ADR 024, 26 nov 2026): `update_settings` valida solo la forma di `holiday_country` (due lettere maiuscole, ISO 3166-1 alpha-2); l'elenco dei paesi supportati è `HOLIDAY_COUNTRIES` in `src/utils/holidays.ts` e un codice non in elenco vale "nessuna festività". Le tre chiavi sono facoltative nel JSON in ingresso (default sopra). Festività e fasi lunari sono calcolate nel frontend e non passano dall'IPC.

Formato orario (ADR 026, 1 gen 2027): `time_format` è validata da `update_settings` ed è facoltativa nel JSON in ingresso (default `"system"`); un valore salvato non valido torna `"system"`. `system` si risolve con `system_time_format`. Tray e notifiche usano lo stesso formato e il tray si aggiorna al cambio.

Promemoria predefinito (ADR 027, 1 gen 2027): `default_reminder` è `null` (nessuno) oppure 5, 10, 15 o 30 minuti; validata da `update_settings` e facoltativa nel JSON in ingresso (default `null`); un valore salvato non valido torna `null`. Lo applica il frontend ai nuovi eventi con orario, passando `reminders` a `create_event`: il backend non aggiunge promemoria.

Lingua (ADR 022, 25 nov 2026): `language` è validata da `update_settings`. Il frontend risolve `system` con le lingue della WebView (prima supportata, altrimenti `en`) e chiama `set_ui_language(lang)` con `lang` in `it | en | es | fr | de`: il backend la salva come `resolved_language` (chiave di `app_settings`), la usa per menu del tray e notifiche, e all'avvio successivo riparte da lì (inglese se assente).

| Comando | Argomenti | Ritorno |
|---|---|---|
| `set_ui_language` | `lang` | `void`; errore `invalid_input` per `system` o una lingua non supportata |

Eventi backend -> frontend (Tauri `emit`, nomi esatti):
- `tray-new-event` (nessun payload): il frontend apre l'editor di un nuovo evento
- `tray-open-event` (payload `{ eventId }`): il frontend apre l'editor su quell'evento

Comportamento:
- con `close_to_tray` la X nasconde la finestra; si esce solo da "Quit" nel menu del tray. La prima volta che succede, una notifica nativa avvisa che l'app resta nel tray
- "Next event" nel menu mostra il prossimo evento non ancora finito dei calendari visibili (`HH:MM Titolo`, o "No upcoming events"), letto da SQLite; si aggiorna all'avvio, dopo ogni create/update/delete/visibilità, a fine sync e ogni 60 secondi; il clic apre l'evento
- `start_minimized` vale solo quando l'app parte dall'avvio automatico di Windows (argomento `--autostart`): parte nascosta nel tray. Avvio manuale: finestra sempre visibile

## Costanti

- Vite dev server: porta 1420 (`devUrl` in `tauri.conf.json`)
- identifier: `app.windozcal.desktop`, productName: `WinDozCal`
- Intervallo sync periodico: 5 minuti (PRD §22)
