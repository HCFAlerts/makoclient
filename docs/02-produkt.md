# Produkt

## Verze Minecraftu

| Pořadí | Verze | Protokol | Kdy |
| --- | --- | --- | --- |
| 1 | 1.8.9 | 47 | Jako první. Hlavní PvP komunita. Horizon ji nemá. |
| 2 | 1.21.11 | ověřit | Až když hráči na 1.8.9 zůstávají (bod rozhodnutí B). |
| 3 | 26.x (aktuální) | ověřit | Až po 1.21.11. |

I mezi 1.21.11 a 26.x jsou rozdíly v protokolu a renderování. Každá verze je vlastní práce.

## Platformy

| Platforma | Kdy | Testuje | Poznámka |
| --- | --- | --- | --- |
| Windows 10/11 x64 | Den 1 | Zakladatel (PC) | DX12 a Vulkan |
| Linux x64 | **Den 1** | Zakladatel (laptop) | Vulkan, záloha OpenGL. X11 i Wayland. |
| macOS (Apple Silicon) | Později | Kamarád s Macem | Metal. Potřebuje Apple Developer účet (99 USD/rok) kvůli notarizaci. |

- Builds pro všechny 3 systémy dělá CI (GitHub Actions má Windows, Linux i macOS stroje). Mac tedy nemusíme mít, jen ho testovat.
- Linux balíčky: AppImage a `.deb` na startu. Flatpak později.
- Windows instalátor: přes Tauri bundler (NSIS nebo MSI).

## Jen multiplayer

Klient nepotřebuje singleplayer, generování světa ani integrovaný server.
Pořád ale potřebuje přesný pohyb, interakce, render a stav ze serveru.

## PvP funkce (MVP)

- Keystrokes, CPS, FPS, ping
- Armor HUD, potion HUD
- Toggle sprint / sneak
- Zoom
- **Freelook** (rozhlížení bez otočení postavy). Jen kde ho server dovolí.
- HUD editor (přetahování prvků)
- Crosshair editor
- **Vestavěná optimalizace:** nativní engine je optimalizace sám o sobě. Techniky jako v Sodiu, Lithiu nebo FerriteCore (rychlejší render, logika, menší RAM) jsou v jádře. Jen nápady, ne jejich kód.

## Sociální funkce

- Přátelé, online stav („hraje na Hypixelu“).
- Party a pozvánky na server jedním klikem.
- Chat mezi přáteli.
- Respektuje omezení dětských Xbox účtů (viz [08-pravo.md](08-pravo.md)).

## API pro servery

Server může vypnout funkci (například freelook nebo minimapu). Tak to dělá Lunar (Apollo). Servery nám pak věří a nebanují nás.

## Mody

Minecraft má obrovské množství modů. Bereme si z nich **nápady**.

- Funkce a nápady chráněné nejsou. Napíšeme je znovu od nuly podle popisu a videa (s AI je to rychlé).
- Obecný převodník Java → Rust není realistický. Mody používají vnitřní kód Minecraftu (Mixins, Fabric API) a ten v našem enginu neexistuje.
- Realistický je **AI port po jednom modu** do našeho mod API.
- Originální Java mody v našem enginu nepoběží. Mod store v launcheru nabízí jen naše mody.
- Mody běží ve **WASM sandboxu** (návrh): mod nemůže ukrást účet ani číst soubory. Viz [05-bezpecnost.md](05-bezpecnost.md).
- Autoři můžou nahrávat **vlastní** mody do storu (jako Modrinth).

Pravidla podle licence původního modu: [08-pravo.md](08-pravo.md#mody-a-licence).

## UI

- **Launcher:** Tauri (Rust + webové UI). Feather launcher je Electron (`.exe` má 214 MB). Tauri používá WebView systému, takže bude mnohem menší.
- **UI ve hře:** vlastní, na wgpu.
- Feather launcher (`Downloads/feather_windows.zip`) je reference pro UX. Jen se díváme a spouštíme ho. Kód, assety ani design 1:1 nekopírujeme.
