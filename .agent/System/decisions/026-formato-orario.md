# 026 Formato orario a 12 o 24 ore

## Contesto
Issue #2 su GitHub (5 dic 2026): le ore della griglia sono fisse a 24 ore, mentre i campi orario dell'editor (`<input type="time">`) seguono la localizzazione della WebView e possono mostrare AM/PM. Le altre ore seguono la lingua dell'interfaccia, tray e notifiche sono fissi a 24 ore. Il PRD non prevede un formato orario (§34 General): questa è un'estensione.

## Decisione
- Nuova preferenza `time_format` in `Settings`: `system` (default), `12h`, `24h`; salvata e validata come in ADR 018, nessuna migrazione.
- `system` segue il formato dell'ora breve di Windows (Impostazioni › Data/ora › Area geografica), non la lingua dell'interfaccia. Lo legge il backend; il frontend lo chiede con il comando `system_time_format`.
- Un solo formato ovunque: griglia, eventi, agenda, mese, ricerca, Quick Add, fasi lunari, orario di lavoro, editor, tray e notifiche.
- Il campo orario nativo non permette di scegliere il formato: nell'editor lo sostituisce un campo di testo proprio, che accetta entrambe le scritture (`21:30`, `9:30 pm`) e mostra quella scelta. Il valore interno resta `HH:MM`.
- A 12 ore: `9:30 AM`, mezzanotte `12:00 AM`, mezzogiorno `12:00 PM`; griglia `9 AM`. A 24 ore: `09:30`. Stesso testo in tutte le lingue.
- Impostazioni si apre su Generale, prima sezione dell'elenco (stessa issue).

## Conseguenze
- Chi ha Windows a 12 ore vede cambiare le ore dopo l'aggiornamento, senza toccare nulla.
- Un cambio del formato in Windows vale dal riavvio dell'app per la finestra.
- Si perde il selettore a comparsa del campo orario nativo.

## Stato
Accettato (1 gen 2027): il proprietario ha approvato il lavoro sull'issue #2, punti 1 e 4.
