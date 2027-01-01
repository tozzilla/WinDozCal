# 028 Build ARM64 per Windows

## Contesto
Il PRD (riga "Windows 11 x64", piattaforma iniziale) non prevede ARM64. Il codice compila per `aarch64-pc-windows-msvc` senza modifiche e il proprietario ha chiesto la build il 1 gen 2027. È un'estensione dichiarata.

## Decisione
- Ogni release pubblica anche `_arm64-setup.exe` e `_arm64_en-US.msi`, con le firme dell'updater. Finché nessuno la prova su un PC ARM resta indicata come sperimentale.
- `latest.json` ha due voci: `windows-x86_64` e `windows-aarch64`. L'updater sceglie in base all'architettura del programma, non del PC: chi usa la x64 su ARM resta sulla x64 finché non installa a mano la ARM64.
- Gli installer firmati si creano in locale, dove stanno la chiave dell'updater e `.env.local`. GitHub Actions (`.github/workflows/arm64.yml`, avvio manuale, nessun segreto) esegue test, installer non firmati, installazione e avvio su `windows-11-arm`.

## Come si crea
Serve una volta: in Build Tools 2022 i componenti `Microsoft.VisualStudio.Component.VC.Tools.ARM64` e `Microsoft.VisualStudio.Component.VC.Llvm.Clang`, poi `rustup target add aarch64-pc-windows-msvc`. Clang serve a `ring`, che su Windows ARM64 compila solo con quello.

Da Git Bash, dopo le stesse variabili della build x64 (`.env.local` e chiave dell'updater), con le versioni installate di MSVC e SDK:

```bash
BT="C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools"
K="C:/Program Files (x86)/Windows Kits/10/Include/10.0.26100.0"
export PATH="/c/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/Llvm/x64/bin:$PATH"
export INCLUDE="$BT/MSVC/14.44.35207/include;$K/ucrt;$K/shared;$K/um;$K/winrt"
npm run tauri build -- --target aarch64-pc-windows-msvc
```

Senza `INCLUDE` Clang non trova `assert.h`. Gli installer escono in `src-tauri/target/aarch64-pc-windows-msvc/release/bundle/`.

## Conseguenze
- Due build per release, con quattro file in più da caricare; `latest.json` e `SHA256SUMS.txt` coprono entrambe.
- Sul runner l'app gira come amministratore e WebView2 ignora `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`: la porta di debug si imposta con la policy `AdditionalBrowserArguments` in HKLM.
- Non verificati su ARM: accesso a Google, notifiche, tray, trasparenza, `.msi`, aggiornamento automatico.

## Stato
Accettato (1 gen 2027): pubblicazione autorizzata dal proprietario.
