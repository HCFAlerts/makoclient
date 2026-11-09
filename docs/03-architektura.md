# Architektura

Návrh. Změní se, až začneme psát kód.

## Celkový obrázek

```
launcher (Tauri)
   účet, aktualizace, výběr verze, mod store, přátelé
   |
   | spustí
   v
klient (mako-client)
   ├─ jádro hry: svět, entity, inventář (společné pro všechny verze)
   ├─ adaptéry verzí: 1.8.9 → později 1.21.11, 26.x
   │    protokol + chování verze (pohyb, boj, hitboxy)
   ├─ render (wgpu)
   ├─ UI ve hře (wgpu)
   ├─ zvuk
   ├─ mody (WASM sandbox)
   └─ sociální vrstva
         |
         | websocket
         v
backend (mako-backend)
   účty, přátelé, online stav, party, kosmetika, nákupy, čekací listina
```

## Crates (balíčky v Rustu)

Jeden Cargo workspace. Každá crate má jednu práci.

| Crate | Co dělá |
| --- | --- |
| `mako-protocol` | Kódování a dekódování paketů. Moduly podle verze (`v47` = 1.8.9). |
| `mako-net` | Spojení se serverem: TCP (tokio), šifrování AES/CFB8, komprese zlib, login. |
| `mako-auth` | Přihlášení: Microsoft → Xbox Live → XSTS → Minecraft token. Tokeny v systémovém trezoru. |
| `mako-core` | Stav světa: chunky, bloky, entity, inventář. Nezávislé na verzi. |
| `mako-physics` | Pohyb a kolize. Pravidla podle verze. Java float matematika. |
| `mako-version-1_8` | Adaptér 1.8.9: překlad paketů do jádra + chování 1.8.9. |
| `mako-assets` | Načtení textur, modelů a zvuků z instalace hráče. |
| `mako-render` | Render přes wgpu: chunky, entity, částice, obloha. |
| `mako-ui` | UI ve hře: menu, HUD, HUD editor, PvP moduly. |
| `mako-audio` | Zvuk. |
| `mako-mods` | Mod API a WASM sandbox. |
| `mako-social` | Klient pro náš backend. |
| `mako-client` | Hlavní program: okno, vstup, herní smyčka. Spojuje vše dohromady. |
| `mako-launcher` | Tauri aplikace. |
| `mako-backend` | Náš server. |
| `mako-difftest` | Diferenční testy proti skutečné Javě. Viz [04-kompatibilita-a-vykon.md](04-kompatibilita-a-vykon.md). |
| `mako-bench` | Benchmarky výkonu. |

## Hotové open source knihovny

Nepíšeme, co už existuje. Licence musí dovolit closed source (MIT, Apache, Zlib).

| Účel | Knihovna | Licence |
| --- | --- | --- |
| Grafika | `wgpu` (Vulkan, DX12, Metal, OpenGL) | Apache-2.0 / MIT |
| Okno a vstup | `winit` (X11 i Wayland) | Apache-2.0 / MIT |
| Síť | `tokio` | MIT |
| Šifrování | `aes` + `cfb8` (RustCrypto) | Apache-2.0 / MIT |
| Komprese | `flate2` | Apache-2.0 / MIT |
| Text v UI | `glyphon` | ověřit |
| Rozložení UI (flexbox) | `taffy` | MIT |
| Zvuk | `kira` | Apache-2.0 |
| Trezor na tokeny | `keyring` | Apache-2.0 |
| WASM sandbox pro mody | `wasmtime` | Apache-2.0 |
| Launcher | `tauri` | Apache-2.0 / MIT |
| Backend web | `axum` | MIT |
| Databáze | `sqlx` + PostgreSQL | Apache-2.0 / MIT |

**Azalea** (MIT, Rust knihovna pro Minecraft boty): umí protokol a fyziku nejnovější verze (teď 26.2). Dobrá reference nebo základ pro adaptér 26.x později. Pozor: jejich `azalea-viaversion` používá ViaProxy (GPL), ten nepoužívat.

`cargo-deny` v CI hlídá, že žádná závislost nemá GPL ani jinou zakázanou licenci.

## Adaptéry verzí

Každá verze implementuje stejné rozhraní (trait):

- **protokol:** pakety dané verze ↔ události jádra (například „blok změněn“, „entita se pohnula“),
- **pohyb:** pravidla fyziky dané verze,
- **boj:** 1.8.9 bez cooldownu, 1.9+ s cooldownem,
- **hitboxy bloků:** liší se mezi verzemi (například žebříky, lekníny).

Jádro neví, jaká verze běží. Novou verzi přidáme jako nový adaptér.

## Assety

- Bereme je z instalace hráče. **Nikdy je nedistribuujeme.**
- 1.8.9: textury, modely a jazyky jsou uvnitř `versions/1.8.9/1.8.9.jar`. Zvuky jsou v `assets/` podle indexu `assets/indexes/1.8.json`.
- Když hráč 1.8.9 nemá, launcher ji stáhne od Mojangu pro jeho účet (jako Horizon).
- Pozor: modely entit v 1.8.9 nejsou v souborech, jsou v Java kódu. Musíme je postavit sami. Je to jedna z těžších částí.

## Java float matematika

Fyzika musí dávat stejná čísla jako Java, jinak anticheat flagne.

- Počítat v `f32` a `f64` přesně tam, kde to dělá Java.
- Stejné pořadí operací. Žádné `mul_add` (FMA mění výsledek).
- Minecraft 1.8.9 počítá sinus z tabulky (65 536 hodnot), ne přesně. Musíme to udělat stejně.
- Každé pravidlo ověřit diferenčním testem.

## Přihlášení

1. Launcher: Microsoft přihlášení (device code nebo okno prohlížeče) s naším Azure client ID.
2. Xbox Live → XSTS token (obsahuje věkovou skupinu `agg`).
3. Minecraft token + ověření, že účet hru vlastní.
4. Refresh token uložený v systémovém trezoru. Minecraft token jen v paměti.
5. Náš backend **nikdy** nedostane Microsoft tokeny. Viz [05-bezpecnost.md](05-bezpecnost.md#přihlášení-k-našemu-backendu).

## Backend

- Rust (`axum`) + PostgreSQL. Websocket pro online stav a party.
- Hosting v EU (například Hetzner). Hodí se ke sdělení „EU“.
- Na startu jeden server. Pro virální vlnu: čekací listina + zátěžový test + možnost přidat servery.
- Platby přes Stripe webhooky.

## Repo

```
mako/
  Cargo.toml          workspace
  crates/             všechny crates
  launcher/           Tauri (Rust + webové UI)
  backend/
  docs/               tato dokumentace
  tools/              skripty: benchmark, difftest, release
  .github/workflows/  CI
  CLAUDE.md           pravidla pro AI
  MODS_PERMISSIONS.md svolení od autorů modů
```

Privátní GitHub repo.
