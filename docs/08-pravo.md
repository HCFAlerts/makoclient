# Právo a licence

Zakladatel teď nechce řešit firmu ani právníka. Tady jsou pravidla, která platí i tak.

## Firma

- Zatím žádná. Stripe účet je ověřený přes tátu.
- OSVČ až při příjmu kolem 20 000 Kč měsíčně nebo při velkém růstu.
- Pozor: právně prodává ten, na koho je Stripe účet (táta). Příjem a daně jsou jeho.

## Mojang

- **Nikdy** nekopírovat dekompilovaný kód Mojangu.
- Žádné assety Minecraftu v našich souborech. Bereme je z instalace hráče.
- Slovo „Minecraft“ nesmí být v názvu ani v logu.
- Microsoft přihlášení: vlastní Azure app + schválení Mojangem. **Zažádat hned**, trvá to týdny. Nikdy nepoužívat client ID jiného launcheru.
- Mojang může schválení zrušit. Pak se nikdo nepřihlásí. Proto pravidla dodržovat, i když je dnes nikdo nevymáhá.

## Kosmetika a pláště

- Pravidla Mojangu podle všeho zakazují prodávat pláště a věci, které vypadají jako plášť. Platí to i pro plášť „zdarma“ v placeném balíčku.
- Výslovné povolení prodeje kosmetiky je v Usage Guidelines v části o **serverech**. Pro vlastní klient to automaticky neplatí.
- EULA omezuje vydělávání na modech.
- Early access = platba za přístup ke klientu. To je riskantnější než prodej kosmetiky.
- Záloha, když early access nepůjde: beta zdarma, placená jen kosmetika.
- Zdroje: [Minecraft EULA](https://www.minecraft.net/en-us/eula), [Usage Guidelines](https://www.minecraft.net/en-us/usage-guidelines).

## Kód jiných projektů

- **Horizon** je MIT. Inspirace je OK. Zkopírovaný kód musí mít jejich licenční text.
- **Nekopírovat** kód z GPL/LGPL projektů: ViaVersion, ViaFabricPlus, ViaProxy, Iris, OpenJDK.
- `cargo-deny` v CI kontroluje licence závislostí.
- Pravidla pro AI v `CLAUDE.md`: žádné kopírování GPL kódu.

## Mody a licence

Funkce a nápady chráněné nejsou. Kód ano.

| Licence původního modu | Co uděláme | Kde bude |
| --- | --- | --- |
| Funkce / nápad (bez kódu) | Napíšeme od nuly | Vestavěné v klientu |
| MIT, Apache | Port + uvedeme autora a licenci | Vestavěné nebo ve storu |
| GPL, LGPL | Port jako **samostatný open source mod** se stejnou licencí. Klient zůstane closed. | Jen ve storu, volitelná instalace |
| ARR, PolyForm, bez licence | Jen s **písemným svolením** autora | Podle dohody |

- Automaticky převedený kód (Java → Rust) je pořád kód autora. Uvést autora nestačí.
- U GPL je hranice „samostatný mod“ / „součást klientu“ šedá zóna. Mod komunikuje jen přes veřejné mod API.
- Sodium má podle všeho licenci PolyForm Shield. Ověřit aktuální licenci.
- Proč je to reálné riziko:
  - Vývojář Irisu donutil Horizon kód smazat (říjen 2026).
  - DMCA žádost na GitHub, hosting, Stripe nebo TikTok může zastavit launch.
  - Skandál „Mako krade mody“ zničí sdělení „jsme důvěryhodní“.

**Jak získat svolení od autora:**
1. Napsat na Discord, e-mail nebo GitHub: co chceme portovat, že jde o closed source klient s placenou kosmetikou a co nabízíme (uvedení autora, odkaz, podíl z prodeje).
2. Souhlas musí být **písemný**. Uložit screenshot nebo e-mail.
3. Zapsat do `MODS_PERMISSIONS.md`: mod, autor, datum, podmínky.

„Oficiální port“ se svolením autora je navíc dobrý marketing.

## Věk a GDPR

- **Věk: 13+.**
- Při registraci čteme věkovou skupinu z Xbox účtu (pole `agg` v XSTS tokenu: Adult / Teen / Child). Přesný věk Microsoft nedává.
- Pod 15 let (hranice v ČR): checkbox „zakládá se s rodičem a rodič souhlasí“.
- Respektovat omezení dětských Xbox účtů (chat, multiplayer). Mojang je vrací v player attributes (`privileges`). Když je chat zakázaný, náš chat a přátelé musí být vypnuté taky.
- Ukládat jen nutná data. Viz [05-bezpecnost.md](05-bezpecnost.md#backend).
- DSA: chat a přátelé = moderace a možnost nahlásit obsah.

## Spotřebitelé (EU)

- Výrazný checkbox o vzdání se práva na odstoupení. Viz [07-penize.md](07-penize.md#vracení-peněz).
- Žádný falešný nedostatek ani falešná čísla v marketingu.

## Značka

- Název **Mako Client**. Ochrannou známku „Mako“ ověřit na [TMview](https://www.tmdn.org/tmview/).
