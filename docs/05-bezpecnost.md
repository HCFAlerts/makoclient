# Bezpečnost

Bezpečnost je hlavní sdělení. Musí být navržená od začátku, ne dodělaná.

## Hrozby

Na co útočníci v Minecraft scéně opravdu míří:

| Hrozba | Příklad |
| --- | --- |
| Krádež tokenu | Falešný mod nebo „klient“ pošle token útočníkovi. Ten pak hraje za hráče. |
| Falešný instalátor | Někdo šíří „Mako Client“ s virem (RAT). |
| Podvržená aktualizace | Útočník podstrčí falešný update. |
| Škodlivý mod | Mod ze storu krade tokeny nebo soubory. |
| Škodlivý server | Server pošle rozbitý paket a snaží se shodit nebo ovládnout klienta. |
| Únik z backendu | Někdo ukradne databázi. |
| Podvod s platbami | Kradené karty, chargebacky. |

## Tokeny

- Refresh token jen v **systémovém trezoru** (crate `keyring`):
  - Windows: Credential Manager,
  - Linux: Secret Service (GNOME Keyring, KWallet),
  - macOS: Keychain.
- Minecraft access token jen v paměti, nikdy na disku.
- Tokeny nikdy v logu, v hlášení pádu ani v URL.
- Odhlášení smaže tokeny z trezoru.

## Přihlášení k našemu backendu

Náš backend **nikdy** nedostane Microsoft ani Minecraft token.

Postup (stejný trik jako Minecraft servery):
1. Backend pošle klientu náhodný kód.
2. Klient oznámí Mojangu „připojuji se“ s tímto kódem (`sessionserver.mojang.com/session/minecraft/join`).
3. Backend se zeptá Mojangu, jestli se hráč opravdu připojil (`hasJoined`).
4. Mojang potvrdí → backend ví, kdo hráč je. Vydá vlastní krátký token jen pro náš backend.

Marketing: „Nikdy nevidíme tvoje heslo ani token.“

## Aktualizace

- Každá aktualizace je **podepsaná** (Tauri updater používá podpisy Ed25519).
- Soukromý klíč offline, ne na serveru a ne v CI bez ochrany.
- Jen HTTPS.
- Klient odmítne aktualizaci bez platného podpisu.
- Možnost vrátit se na předchozí verzi.

## Podpis programu (code signing)

- **Windows:** code-signing certifikát. Bez něj SmartScreen a antiviry hlásí neznámý `.exe`. Reputace roste s počtem stažení.
  - Cena a dostupnost: ověřit (orientačně 100–400 EUR/rok, nebo Azure Trusted Signing).
  - Certifikát se vydává na dospělou osobu nebo firmu, tedy na tátu.
- **Linux:** podepsat AppImage (GPG) a zveřejnit kontrolní součty (SHA-256).
- **macOS:** Apple Developer účet + notarizace (později).
- Jen jeden oficiální zdroj stažení: web Mako. Ve videích to opakovat: „stahuj jen z makoclient.com“.

## Mody: WASM sandbox (návrh)

Nativní mody (jako `.hnmod` v Horizonu) jsou běžný program s plným přístupem k PC. Mohou ukrást token. Proto:

- Mody běží ve **WASM sandboxu** (`wasmtime`).
- Mod vidí jen to, co mu povolíme (HUD, vstup, stav hry).
- Mod nemá přístup k souborům, síti ani tokenům.
- Mody ve storu jsou podepsané a zkontrolované.

Marketing: „Mod ti nikdy nemůže ukrást účet.“

## Ochrana proti škodlivým serverům

- Rust chrání paměť, ale i tak:
  - limity velikosti paketů, NBT hloubky a délky textů,
  - fuzzing dekodérů paketů (`cargo-fuzz`),
  - `unsafe` jen v malých, zkontrolovaných modulech.

## Backend

- Hosting v EU (například Hetzner). TLS všude.
- Minimum dat (GDPR): Minecraft UUID, jméno, přátelé, nákupy. Žádná hesla (přihlášení je přes Microsoft).
- IP adresy v logu jen krátce (například 14 dní).
- Šifrované zálohy databáze.
- Limity požadavků (rate limiting) proti spamu a útokům.
- Platební karty nikdy nevidíme, řeší je Stripe.

## Proces

- `cargo audit` a `cargo deny` v CI (známé chyby v závislostech).
- Stránka `security.txt` a e-mail pro hlášení chyb.
- Za nahlášenou chybu odměna v kosmetice (bug bounty).
- Hlášení pádů jen se souhlasem a bez osobních dat (například vlastní GlitchTip v EU).
