# .agent: indice della documentazione

Punto di ingresso per ogni sessione. Leggere prima di pianificare; aggiornare dopo aver implementato.

## Stato attuale (1 gen 2027)

Release v0.9.0 (1 gen 2027): promemoria predefinito e rotella nel Mese (ADR 027), dall'issue #2, e Quick Add che legge "domani" senza orario come tutto il giorno. Lo stesso giorno la v0.8.0: formato orario a 12 o 24 ore (ADR 026) e Impostazioni aperte su Generale. Prima, v0.7.0 (31 dic 2026): finestra in vetro, pannelli satinati ed effetti di luce (ADR 025); la 0.6.3 ha portato la rifinitura grafica. Ancora prima: v0.6.0-0.6.2 (numero della settimana, festività, fasi lunari, icona del tray con il giorno, nuova icona dell'app), v0.5.4 (Google Calendar, CalDAV, cinque lingue). Fase 2 completata con v0.4.0 (aperta la verifica Microsoft con account reale). Test: frontend 159/159, Rust 152/152. Alla 0.9.0 si è aggiunta la build ARM64 sperimentale (ADR 028), stesso codice.

### Seguiti aperti dai piani archiviati

- "Oggi" non si aggiorna a mezzanotte in Mese e Agenda.
- `.impeccable/design.json` non allineato a `DESIGN.md`.
- Barra del titolo integrata nel vetro: da decidere.
- Google: riconnessione dopo la scadenza del token e ritorno di "Prova spostamento" su Lavoro, non risultano verificati.
- CalDAV: ADR 023 ancora Proposto; provato solo con Radicale (non con Baïkal, Nextcloud, Synology, iCloud); dominio registrabile degli href con un elenco corto invece della Public Suffix List.
- Microsoft: le eccezioni e le cancellazioni di una serie si leggono solo nella finestra di sync (da 30 giorni prima del primo sync, ADR 014), mentre la serie si espande in locale su tutto il passato: le occorrenze più vecchie cancellate o spostate sul server possono comparire all'orario originale. Dedotto dal codice. Ripreso, con altri rischi di perdita di dati nella stessa sincronizzazione, in [Tasks/microsoft-riconciliazione-serie.md](Tasks/microsoft-riconciliazione-serie.md).

## Gerarchia documenti

In caso di conflitto prevale il livello più alto. Un livello inferiore non può contraddire quello superiore in silenzio: la deviazione si dichiara e si approva.

1. `CLAUDE.md` (root): regole operative del repository.
2. `PRD.md` (root): requisiti di prodotto. Citato per sezione (`PRD §N`), mai copiato.
3. `docs/CONTRACT.md`: confini tecnici condivisi tra `src/` e `src-tauri/` (entità, comandi IPC, costanti).
4. ADR in `System/decisions/`: decisioni architetturali e di prodotto.
5. Piani in `Tasks/`: esecuzione a stage; a lavoro finito vanno in `Tasks/completed/` (non si cancellano: sono la mappa di rollback).

## Indice

| Documento | Contenuto |
|---|---|
| [System/architecture.md](System/architecture.md) | Layering, flusso dati local-first, mappa directory |
| [System/decisions/](System/decisions/) | ADR 001-028 (stato in ciascun file) |
| [Tasks/fase-1.md](Tasks/fase-1.md) | Piano a stage Fase 1 (PRD §42) |
| [Tasks/completed/fase-2.md](Tasks/completed/fase-2.md) | Fase 2 (PRD §43), completata con v0.4.0 (aperta la verifica Microsoft con account reale) |
| [Tasks/fase-3.md](Tasks/fase-3.md) | Bozza Fase 3 (§44) |
| [Tasks/redesign-frontend.md](Tasks/redesign-frontend.md) | Redesign del frontend (Palinsesto) |
| [Tasks/completed/rifinitura-ui.md](Tasks/completed/rifinitura-ui.md) | Rifinitura grafica (0.6.3) e trasparenze (ADR 025, 0.7.0): rilasciate il 31 dic 2026 |
| [Tasks/impostazioni-34.md](Tasks/impostazioni-34.md) | Impostazioni PRD §34: primo giorno, orario di lavoro, durata, calendario predefinito, compact mode |
| [Tasks/completed/release-0.5.4.md](Tasks/completed/release-0.5.4.md) | Release 0.5.4: Google nell'app pubblica, decisioni, verifiche e comando di build |
| [Tasks/completed/i18n-caldav.md](Tasks/completed/i18n-caldav.md) | Localizzazione it/en/es/fr/de (ADR 022) e account CalDAV (ADR 023): rilasciati con la 0.5.4 (26 nov 2026) |
| [Tasks/settimana-festivita-lune.md](Tasks/settimana-festivita-lune.md) | Numero della settimana, festività nazionali, fasi lunari (ADR 024) e fix degli eventi tutto il giorno: rilasciati con la 0.6.0 (26 nov 2026) |
| [Tasks/completed/promemoria-rotella.md](Tasks/completed/promemoria-rotella.md) | Promemoria predefinito e rotella nel Mese (ADR 027): rilasciati con la 0.9.0 (1 gen 2027) |
| [Tasks/microsoft-riconciliazione-serie.md](Tasks/microsoft-riconciliazione-serie.md) | Indagine sulla sincronizzazione delle serie Microsoft, stage 1 fatto (1 gen 2027): problemi confermati sul server simulato; stage 2 in attesa di client ID e account di prova |
| [Tasks/sposta-evento-calendario.md](Tasks/sposta-evento-calendario.md) | Spostare un evento tra calendari (bug stage 5) e UNTIL a data delle serie Google |
| [../DESIGN.md](../DESIGN.md), [../PRODUCT.md](../PRODUCT.md) | Sistema visivo e verità di prodotto (skill impeccable) |

## ADR

| N. | Tema | Stato |
|---|---|---|
| 001 | Tauri 2 come shell desktop | Accettato |
| 002 | SQLite local-first nel backend Rust | Accettato |
| 003 | `CalendarProvider` e adapter separati | Accettato |
| 004 | Zustand + TanStack Query | Accettato |
| 005 | Segreti in Windows Credential Manager | Accettato |
| 006 | Renderer calendario: custom | Accettato |
| 007 | Conflitti: server wins, pending preservati | Accettato nel principio |
| 008 | Licenza duale MIT OR Apache-2.0 | Accettato |
| 009 | Modalità locale senza account | Accettato |
| 010 | Dettaglio evento e `conference_url` (deviazione da PRD §12) | Accettato |
| 011 | Ricorrenze espanse nel backend | Accettato |
| 012 | `Ctrl + N` apre Quick Add (conflitto §8/§25) | Accettato, da confermare |
| 013 | Eccezioni delle ricorrenze e divisione delle serie | Accettato |
| 014 | Sincronizzazione Microsoft Graph | Accettato |
| 015 | Aggiornamenti automatici firmati | Accettato |
| 016 | Redesign del frontend: Palinsesto | Accettato |
| 017 | Aspetto degli eventi e colore dei calendari | Accettato |
| 018 | Preferenze del calendario nelle impostazioni | Accettato |
| 019 | Sincronizzazione Google Calendar | Accettato |
| 020 | Spostamento di eventi tra calendari | Accettato |
| 021 | Modifiche rifiutate dal server | Accettato |
| 022 | Localizzazione dell'interfaccia: it, en complete; es, fr, de secondarie (estende il PRD) | Accettato |
| 023 | CalDAV: priorità e perimetro | Proposto |
| 024 | Numero della settimana, festività nazionali, fasi lunari (estende il PRD) | Accettato |
| 025 | Trasparenze ed effetti di luce (aggiorna ADR 016) | Accettato |
| 026 | Formato orario a 12 o 24 ore (estende il PRD) | Accettato |
| 027 | Promemoria predefinito e rotella nel Mese (estende il PRD) | Accettato |

"Accettato" = deriva direttamente dal PRD. Nuovo ADR: numero successivo, formato Contesto / Decisione / Conseguenze / Stato.

## Convenzioni

- Feature multi-giorno: piano a stage in `Tasks/`, aggiornato mentre si procede.
- A fine sessione, e prima di ogni compattazione: aggiungere al piano attivo fatto / bloccato e perché / prossimo / cambi di ambiente.
- Avvio del progetto: `init.sh` a root.
