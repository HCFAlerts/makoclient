# Peníze

## Early access

- Placený slot do bety: **15 USD**.
- Slevový kód podle kanálu: **7,99 USD**.

**Co hráč dostane:**
- Přístup do bety (1.8.9) dřív než ostatní.
- Exkluzivní kosmetika „Early“: křídla nebo aura. **Ne plášť** (viz [08-pravo.md](08-pravo.md#kosmetika-a-pláště)). Už nikdy se nebude prodávat.
- Odznak „Early“ v seznamu přátel a u jména.
- Role na Discordu + soukromý kanál s vývojáři.
- Hlasování o nových funkcích.
- Jméno v titulcích klientu.
- **1 pozvánka pro kamaráda.** Pozvaný dostane plášť „Invited“ zdarma. Virální smyčka: kamarád hraje, vidí kosmetiku a pozve dalšího.
  - Plášť „Invited“ jde získat zdarma i jinou cestou (Discord nebo čekací listina). Pak je jasné, že se plášť neprodává.

**Slevové kódy:**
- `TIKTOK`, `YT` a vlastní kód pro každého tvůrce (tvůrce dostane podíl).
- Kódy unikají (Discord, Reddit). Proto navíc:
  - UTM odkazy (odkazy se značkou kanálu),
  - otázka při nákupu: „Kde jsi nás našel?“
- Realita: skoro každý kód najde. Skutečná cena je 7,99 USD. 15 USD je „kotva“.

**Precedent Featheru:** kolem roku 2021 prodával plášť asi za 12,50 USD. Ke koupi byl přístup do bety a pozvánky pro kamarády. ([Hypixel fórum](https://hypixel.net/threads/what-is-feather-client.4931376/), ne oficiální oznámení.) Dnešní pravidla Mojangu jsou přísnější.

## Čekací listina zdarma

- Neřadí se podle pořadí. Přístup dáváme ručně: YouTuberům, tvůrcům a každý den pár náhodným lidem (giveaway).
- Žádná falešná čísla („jsi #4512“) ani falešný nedostatek („zbývá 10 slotů“). V EU to zakazuje zákon.

## Vracení peněz

- **Rozhodnuto:** vrátit peníze na žádost do 48 hodin. Vrácení je levnější než chargeback.
- Výrazný checkbox při nákupu: „Chci obsah hned a vzdávám se 14denního práva na odstoupení.“ Velké písmo, ne předem zaškrtnutý.
- Když klient vůbec nefunguje, odpovídáme za vadu i tak.
- Kdo zaplatil, čeká hotový produkt. Všude jasně psát „beta“.
- Chargeback jde udělat vždy. Moc sporů = Stripe může zablokovat účet.

## Platby

- **Stripe Managed Payments.** Stripe je merchant of record a řeší DPH za nás.
- Stripe účet je ověřený přes tátu.
- PayPal možná později jako druhá brána. Zatím ne.

## Později

- Kosmetika (ne pláště). Spolupráce s tvůrci, podíl z prodejů.
- Předplatné jen tehdy, když bude služba, za kterou lidé chtějí platit každý měsíc.
- Hosting serverů až mnohem později.

## Modelový výpočet

2 % aktivních hráčů nakoupí za měsíc, každý 200 Kč. Jen ilustrace.

| Aktivní hráči za měsíc | Nakupující | Platby za měsíc |
| ---: | ---: | ---: |
| 1 000 | 20 | 4 000 Kč |
| 10 000 | 200 | 40 000 Kč |
| 25 000 | 500 | 100 000 Kč |
| 50 000 | 1 000 | 200 000 Kč |
| 100 000 | 2 000 | 400 000 Kč |

Z toho ještě odečíst daně, poplatky, vratky, podíly tvůrcům a provoz. Pravidelný příjem vznikne jen tehdy, když lidé nakupují opakovaně.

## Náklady (orientačně, ověřit)

| Položka | Kdy | Cena |
| --- | --- | --- |
| Doména | Fáze 0 | stovky Kč za rok |
| Server pro backend (EU) | Fáze 5 | od stovek Kč měsíčně |
| Code-signing certifikát (Windows) | Před betou | 100–400 EUR za rok |
| Apple Developer (macOS) | Až s macOS | 99 USD za rok |
| Stripe poplatky | S prvním prodejem | % z každé platby |
