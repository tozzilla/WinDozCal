# Rifinitura grafica completa

Stato: implementata e verificata il 30 dic 2026. Perimetro: stile Palinsesto invariato (ADR 016), difetti corretti e schermate portate allo stesso livello. Nessuna dipendenza nuova, scorciatoie invariate.

## Fatto

- Header: a 900px il pulsante `+` usciva dalla finestra; ora le misure seguono la larghezza dell'header. Titolo intero in it/de/fr/es/en a 900, 1024, 1280 e 1440px.
- Giorno e Settimana: la linea IN ONDA passa dietro gli eventi e non copre il testo.
- Mese: solo barre intere in base all'altezza della cella, ora d'inizio dove c'è spazio (`src/calendar/monthChips.ts`, con test).
- Agenda: ora di fine, nome del calendario, giorno fisso allo scorrimento.
- Editor: piede con le azioni sempre visibile; campi condivisi in `src/components/ui/field.ts`.
- Controlli nativi (select, checkbox, radio, data e ora) ridisegnati in `src/index.css` per i due temi.
- Impostazioni: righe condivise in `src/settings/rows.tsx`, tema con selettore segmentato, account con barretta di canale. Nuova chiave `theme.label` nelle cinque lingue.
- `translate()` cerca la chiave semplice nella lingua attiva prima del ripiego inglese (test aggiunto).

## Verifiche

- Typecheck pulito, vitest 103/103. Rust non toccato, test Rust non eseguiti.
- App Tauri con profilo devtest a 1280x800, tema chiaro: settimana, mese, agenda, editor, Generale, Aspetto.
- Solo in Edge headless con `?demo`: tema scuro, 900x600, primo avvio con form CalDAV, account e calendari.
- Detector impeccable: resta la banda laterale degli eventi, voluta (ADR 016).

## File toccati

`src/index.css`, `src/utils/date.ts`, `src/accounts/CaldavForm.tsx`, `src/calendar/{AgendaView,MonthView,TimeGrid}.tsx`, `src/calendar/monthChips{,.test}.ts`, `src/components/{CalendarSurface,Header,NoticeBanner,SearchPanel,Sidebar}.tsx`, `src/components/ui/{button.tsx,field.ts}`, `src/events/{AppearanceField,AttendeesField,EventEditor,QuickAdd,RemindersField}.tsx`, `src/i18n/{index,i18n.test}.ts`, `src/i18n/*/settings.ts`, `src/settings/{AccountsSettings,GeneralSettings,SettingsPage,rows}.tsx`, `DESIGN.md`.

## Seguiti

- Mese e Agenda non aggiornano "oggi" a mezzanotte (preesistente).
- `.impeccable/design.json` non è allineato a `DESIGN.md`.
- Commit e release: da decidere.

## Registro (31 dic 2026)

- Rifinitura pubblicata con la 0.6.3 (commit e1c44e5): hash dell'installer ed endpoint dell'updater verificati. Test: 103/103 frontend, 143/145 Rust (i due Microsoft noti).
- Trasparenze ed effetti di luce ([ADR 025](../System/decisions/025-trasparenze.md)): implementati e verificati nell'app Tauri (chiaro, scuro, interruttore; scorrimento a 75 fps con e senza vetro). Approvati dal proprietario, rilasciati con la 0.7.0.
