# Ambienti Codex per Windows

Scarica [il programma di installazione per Windows x64](https://github.com/IlTeo285/codex-tray/releases/latest/download/Ambienti-Codex-Setup-x64.exe) sul PC di destinazione. Esegui l’installer e scegli **Avvia Ambienti Codex**. L’installazione vale per l’utente Windows corrente. Il menu Start contiene anche **Ambienti Codex → Impostazioni proxy**.

## Collegare Codex al proxy

Serve Codex Desktop per Windows con supporto ai provider personalizzati con `auth.command`. Il server deve esporre l’API Responses e accettare un token Bearer.

1. Apri **Impostazioni…** dall’icona della tray.
2. Inserisci l’URL base fornito dal gestore del servizio, ad esempio `https://proxy.example.org/v1` e il tuo token. Con HTTP il token viaggia in chiaro. Per un servizio remoto usa HTTPS.
3. Premi **Salva**, seleziona **Proxy** dalla tray, chiudi e riapri Codex Desktop e avvia una nuova chat. Scegli il modello dal selettore di Codex. Se cambi URL, seleziona di nuovo **Proxy**.
4. Per tornare alla configurazione precedente, seleziona **Codex** e riapri l’app. Sui PC che hanno già i collegamenti delle modalità personali, la tray conserva l’integrazione con questi collegamenti.

Le impostazioni sono cifrate con Windows DPAPI in `%LOCALAPPDATA%\AmbientiCodex\settings.dat`. Ogni destinatario inserisce le proprie credenziali. Nel file `config.toml` di Codex compaiono l’URL e il comando con cui Codex recupera il token. Il programma usa `CODEX_HOME` se impostato, altrimenti `%USERPROFILE%\.codex`.

Per aggiornare, chiudi Impostazioni, scegli **Esci** dalla tray ed esegui il nuovo installer. Per disinstallare, chiudi la tray e usa **App installate → Ambienti Codex**. La disinstallazione ripristina il profilo gestito e cancella le impostazioni cifrate.

## Creare l’installer

Su Windows con Rust MSVC, Visual Studio Build Tools con strumenti e runtime C++ x64, Windows SDK e NSIS 3, esegui dalla directory `codex-tray`:

```powershell
.\build-installer.ps1
```

Se NSIS non è nel PATH, passa `-MakeNsis "C:\percorso\makensis.exe"`. Per scegliere una copia redistribuibile di `vcruntime140.dll` x64, usa `-CrtDll`. Lo script crea `dist\Ambienti-Codex-Setup-x64.exe` e include il runtime richiesto dall’eseguibile. L’installer generato è privo di firma digitale.
