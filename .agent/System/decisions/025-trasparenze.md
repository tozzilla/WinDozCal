# 025 Trasparenze ed effetti di luce

## Contesto
Il 31 dic 2026 il proprietario ha chiesto "più effetti grafici, più trasparenze". DESIGN.md prescriveva superfici piatte con un'unica ombra (ADR 016). PRD §31 chiede un'interfaccia minimalista e temi chiaro, scuro e di sistema.

## Decisione
- La finestra usa l'acrilico di Windows 11 (`transparent` e `windowEffects` in `tauri.conf.json`); rail, header e griglia sono semitrasparenti. Tutto passa dai token in `.glass` (`src/index.css`): i componenti non conoscono la trasparenza.
- Gli eventi restano quasi pieni (86%): la leggibilità prevale sull'effetto.
- La luce segue le regole del Palinsesto: alone del colore del canale sugli eventi, rosso solo per il presente (banda IN ONDA ed evento in corso).
- Intestazioni dei giorni fisse dentro lo scorrimento, con gli eventi che passano sotto il vetro. Pannelli e veli sfocano ciò che coprono.
- Impostazioni › Aspetto › Trasparenze, attiva di default; spenta torna il Palinsesto piatto. Si rispettano "riduci trasparenza" e "riduci movimento" di Windows.

## Conseguenze
- Quando la finestra perde il focus Windows può sostituire l'acrilico con una tinta piena: è il comportamento del sistema.
- L'acrilico segue il tema di Windows, non quello scelto nell'app: con un tema forzato diverso cambia solo la tinta che traspare.
- Nessuna dipendenza nuova.

## Stato
Accettato (31 dic 2026): il proprietario ha visto il risultato nell'app e ne ha chiesto la pubblicazione con la 0.7.0.
