# 027 Promemoria predefinito e rotella nel Mese

## Contesto
Issue #2 su GitHub, punti 2 e 3: un promemoria che si applichi da solo ai nuovi eventi e la rotella per cambiare mese. Il PRD non li prevede: §28 descrive il comportamento dei promemoria, §34 elenca la sezione Notifications senza voci, e ADR 018 l'aveva lasciata vuota. È un'estensione.

## Decisione
- Nuova preferenza `default_reminder` in `Settings`: `null` (default, nessuno), 5, 10, 15 o 30 minuti; salvata e validata come in ADR 018, nessuna migrazione. È la prima voce di Impostazioni › Notifiche.
- Vale solo per gli eventi nuovi con orario, creati dall'editor o da Quick Add, come notifica (`popup`). La applica il frontend, come `default_duration`: il backend non aggiunge promemoria da sé.
- Non vale per gli eventi tutto il giorno: l'anticipo si conta dalla mezzanotte e la notifica arriverebbe la sera prima.
- Nell'editor "Tutto il giorno" toglie e rimette il predefinito finché l'utente non cambia i promemoria a mano.
- Un evento nuovo aspetta la risposta delle impostazioni prima di mostrare il modulo; se la lettura fallisce valgono i default.
- Nella vista Mese la rotella porta al mese successivo (giù) o precedente (su). Il renderer lo chiede con `onNavigate`; la logica è in `src/calendar/monthWheel.ts`. Le altre viste usano la rotella per scorrere.

## Conseguenze
- Il promemoria predefinito si salva sull'evento e parte verso Google, Microsoft e CalDAV come uno messo a mano: può avvisare anche sugli altri dispositivi.
- Cambiare la preferenza non tocca gli eventi già creati.
- Un promemoria già scaduto da più di 10 minuti quando si crea l'evento non scatta (`docs/CONTRACT.md`).
- Un colpo molto energico sul touchpad può cambiare più di un mese.

## Stato
Accettato (1 gen 2027): piano approvato dal proprietario.
