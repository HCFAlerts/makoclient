# Kompatibilita a výkon

## Anticheat: chovat se jako Java

Anticheat nevidí jazyk. Vidí pakety a pohyb.

- Pohyb musí být přesně jako ve vanille dané verze, i s chováním Java float matematiky.
- Pakety musí mít stejné pořadí a časování.
- Brand klienta neskrýváme. Chováme se správně, neschováváme se.
- Žádné moduly, které dávají výhodu.

Pozor: „Grim nás neflaguje“ nestačí. Hypixel má Watchdog a říká, že **nezaručuje** bezpečnost žádné modifikace ani je neschvaluje na žádost. Jeden ban může značku zničit. ([Hypixel Watchdog](https://support.hypixel.net/hc/en-us/articles/360019613300-About-the-Hypixel-Watchdog-System))

## Diferenční testy

Stejný vstup pošleme do skutečné Javy i do našeho klientu a porovnáme výsledek. Nejlepší nápad z Horizonu.

**1. Testy fyziky (stopy pohybu):**
- Malý Java program načte jar 1.8.9 z instalace vývojáře (jen lokálně, nikdy do repa).
- Zavolá funkci pohybu hráče se zadaným vstupem (klávesy, rotace, bloky kolem).
- Uloží výsledek každého ticku do JSON (pozice, rychlost, na zemi ano/ne).
- Rust test spustí stejný vstup v `mako-physics` a porovná čísla **přesně**.
- Pro názvy tříd 1.8.9 použít mappings s volnou licencí (Legacy Fabric Yarn, ověřit licenci).
- Případy: chůze, sprint, skok, sneak na hraně, voda, láva, žebřík, pavučina, led, sníh, schody, desky, knockback.

**2. Testy paketů (záznam provozu):**
- Proxy mezi klientem a serverem nahraje pakety.
- Stejný scénář zahrajeme ve vanille 1.8.9 a v Mako.
- Porovnáme pořadí, typy a obsah paketů.

**3. Testovací server s anticheaty:**
- Docker: Paper + ViaVersion/ViaBackwards/ViaRewind (aby šlo 1.8.9) + Grim.
- Offline mode, žádné účty.
- Boti hrají scénáře (PvP, bridge, combo) a čteme flagy.
- Jen pro testy u nás. Nic z toho nedistribuujeme, takže GPL licence pluginů nevadí.

**4. Reálné servery:**
- Až po bodech 1–3.
- Vedlejší účty. Stovky hodin hraní, ne pár her.
- Hypixel, practice servery, menší servery s Vulcanem a Polarem.

Pravidlo: nikdy necommitovat jar Minecraftu, dekompilovaný kód ani assety.

## Výkon: jak ho měřit

Metoda podle Horizonu (`tools/perf_bench.py`).

- Stejný svět, stejná trasa kamery, stejné nastavení pro všechny klienty.
- Měříme:
  - průměrné FPS,
  - 1 % a 0,1 % lows (nejpomalejší snímky),
  - čas startu,
  - RAM,
  - **input lag** (od kliknutí po snímek): NVIDIA Reflex nebo kamera s vysokým FPS.
- Porovnáváme s: vanillou, Lunarem, Dawn a Horizonem.
- Stroje: zakladatelovo PC (Windows), laptop (Linux), slabé PC s integrovanou grafikou. Později Mac od kamaráda.
- Linux: X11 i Wayland.
- Benchmark běží v CI. Když se klient zpomalí, CI selže.
- Výsledky zveřejníme. Každý si je musí umět zopakovat.
