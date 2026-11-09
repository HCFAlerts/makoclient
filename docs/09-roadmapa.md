# Roadmapa

Kód i marketing běží **souběžně**. Rychlé tempo: AI píše většinu kódu.

## Co AI nezrychlí

Kód píše AI rychle. Tyto věci ale čekají na svět, ne na kód:

- **Schválení Mojangem:** týdny. Proto hned ve fázi 0.
- **Anticheat testy:** stovky hodin hraní s vedlejšími účty. Nedají se zkrátit.
- **Diferenční testy:** každé pravidlo fyziky musí sedět přesně. AI kód napíše rychle, ale ladění na přesná čísla trvá.
- **Kontrola člověkem:** každou změnu musí někdo vyzkoušet.
- **Publikum:** TikTok potřebuje týdny pravidelných videí.

## Předpoklady

- Start: 10. 11. 2026.
- Vánoční prázdniny = víc času na kód.
- Termíny jsou odhad. Každou neděli je porovnáme se skutečností (viz [10-organizace.md](10-organizace.md)).

## Fáze

| Fáze | Kdy (odhad) | Produkt | Marketing | Hotovo když |
| --- | --- | --- | --- | --- |
| 0 | do 23. 11. 2026 | Repo a CI, doména, web s čekací listinou, Azure app + žádost u Mojangu | TikTok, Discord, první videa | Žádost odeslaná, web běží, první video venku |
| 1 | do 13. 12. 2026 | Okno, wgpu render, assety 1.8.9 z instalace hráče. **Windows i Linux.** | Devlog „první svět“ | Vidíme svět 1.8.9 na obou systémech |
| 2 | do 3. 1. 2027 | Protokol 1.8.9, offline server, chunky a entity | Video „první připojení“ | Chodíme po serveru |
| 3 | do 31. 1. 2027 | Fyzika a boj 1.8.9, diferenční testy, testovací server s Grimem | Video „první PvP“ | Diferenční testy prochází, Grim nás neflaguje |
| 4 | do 14. 2. 2027 | UI, HUD, PvP moduly, benchmark | Srovnání FPS a input lagu | Hratelné PvP, změřená výhoda |
| **A** | **14. 2. 2027** | | | Prototyp porovnaný s jiným klientem + rozhovory s hráči. Je důvod k přechodu? |
| 5 | do 7. 3. 2027 | Microsoft přihlášení, online servery, podepsané buildy a aktualizace, backend základ | Rostoucí čekací listina | Bez banů na Hypixelu (testy běží dál) |
| 6 | **březen 2027** | **Early access** beta, 50–100 testerů, Stripe | Pozvánky po vlnách, slevové kódy | Beta běží, první prodeje |
| **B** | **konec dubna 2027** | | | Kolik testerů hraje i po měsíci? Kupuje někdo? |
| 7 | **květen 2027** | Přátelé, party, kosmetika, mod store (WASM) | Veřejná beta po vlnách, před létem | Veřejná beta |
| 8 | léto 2027 | Adaptér 1.21.11 | | Jen pokud bod B dopadl dobře |
| 9 | později | Adaptér 26.x, macOS | | Jen pokud 1.21.11 funguje |

Když se hráči nevracejí ani k dobře fungující 1.8.9, další verze to nevyřeší.

## Body rozhodnutí

**Bod A (14. 2. 2027):**
- Je klient měřitelně rychlejší nebo plynulejší než Lunar a Dawn?
- Chtějí hráči v rozhovorech přejít? Proč?
- Kolik lidí je na čekací listině?
- Výsledek: pokračovat / změnit směr / skončit.

**Bod B (konec dubna 2027):**
- Kolik z 50–100 testerů hraje i po měsíci?
- Kolik lidí koupilo early access? Ze kterého kanálu?
- Výsledek: veřejná beta + další verze / zlepšit 1.8.9 / skončit.

## Fáze 0: kontrolní seznam

- [x] Privátní GitHub repo `mako-client`
- [x] Pravidla pro AI (`AGENTS.md`, `CLAUDE.md`)
- [ ] CI (Windows + Linux), až bude první kód
- [ ] Koupit doménu (`makoclient.com` nebo `makoclient.gg`)
- [ ] `@makoclient` na TikToku, YouTube a X
- [ ] Discord server
- [ ] Ochranná známka „Mako“ na TMview
- [ ] Web s čekací listinou
- [ ] Azure app registrace (Microsoft účet zakladatele)
- [ ] Žádost u Mojangu o přístup k Minecraft API (potřebuje web a popis)
- [ ] První TikTok video
