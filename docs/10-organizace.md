# Organizace práce

## Role

| Kdo | Co dělá |
| --- | --- |
| Zakladatel | Produkt, rozhodnutí, kód s AI, testy na Windows a Linuxu, TikTok |
| Kamarád | Grafika, kosmetika (Blockbench), videa, testy na Macu |
| AI | Píše kód, dokumentaci a testy. Člověk vše kontroluje. |

## Nástroje

| Na co | Nástroj |
| --- | --- |
| Kód | Privátní GitHub repo |
| Úkoly | GitHub Projects: Backlog → Tento týden → Dělá se → Hotovo |
| CI | GitHub Actions (Windows + Linux, macOS později) |
| Komunikace týmu | Soukromý kanál na Discordu |
| Dokumentace | Složka `docs/` v repu |
| Rozhodnutí | [rozhodnuti.md](rozhodnuti.md) |

## Týdenní rytmus

**Každou neděli, 30 minut:**
1. Co je hotovo tento týden?
2. Čísla: sledující, čekací listina, Discord, prodeje.
3. Sedí roadmapa? Když ne, upravit termíny v [09-roadmapa.md](09-roadmapa.md).
4. Vybrat úkoly na další týden.
5. Naplánovat TikTok videa na další týden.

## Úkoly

- Každý úkol = jedno GitHub issue.
- Malé úkoly: hotové za 1–2 dny.
- Každé issue má „hotovo když“ (jak poznáme, že je hotové).

## Kvalita kódu („dobré vibe kódování“)

- Malé změny. Jedna změna = jeden pull request.
- Každá změna projde CI:
  - `cargo fmt`,
  - `cargo clippy` bez varování,
  - testy,
  - `cargo deny` (licence) a `cargo audit` (bezpečnost),
  - benchmark (nesmí se zpomalit).
- Chování hry vždy ověřit diferenčním testem proti Javě.
- Architektura a rozhodnutí zapsané v `docs/`.
- Člověk zkontroluje každou změnu, než se přijme.

## Pravidla pro AI

Plná pravidla: [AGENTS.md](../AGENTS.md) (pro všechny AI agenty) a [CLAUDE.md](../CLAUDE.md) (navíc pro Claude). Hlavní body:

- Nikdy nekopírovat kód z GPL/LGPL projektů ani dekompilovaný kód Mojangu.
- Nikdy necommitovat jar Minecraftu, assety ani dekompilovaný kód.
- Fyziku psát s Java float matematikou (viz [03-architektura.md](03-architektura.md#java-float-matematika)).
- Každá nová funkce chování = diferenční test.
- Žádné tokeny v logu.
- `unsafe` jen se zdůvodněním.
