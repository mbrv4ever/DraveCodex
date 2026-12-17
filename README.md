# DraveCodex

Offline campagne-wiki voor D&D en andere rollenspellen. Pagina's voor NPC's, locaties, items, sessies en lore, aan elkaar gelinkt. Lokaal en offline, met grote, goed leesbare letters. Onderdeel van de Dravenlock-reeks.

![DraveCodex](snelgids/hoofd.png)

*Categorie: Tools en kantoor · versie 1.0 · nu in Rust: 0,8 MB in plaats van 35 MB*

## 🎬 Uitlegvideo

[![Uitlegvideo DraveCodex](https://dravenlock.nl/video/DraveCodex.jpg)](https://dravenlock.nl/video/DraveCodex.mp4)

[▶ Bekijk de uitlegvideo](https://dravenlock.nl/video/DraveCodex.mp4) (Nederlands, over versie 0.2)

## ⬇️ Downloaden (Windows, niets installeren)

### [👉 Download DraveCodex 1.0](https://github.com/mbrv4ever/DraveCodex/releases/latest)

1. Download het **.zip**-bestand en pak het uit (rechtsklik → **Alles uitpakken...**).
2. Laat **DraveCodex.exe** en **WebView2Loader.dll** samen in de map staan.
3. Dubbelklik op **DraveCodex.exe**.

> Zie je een blauw scherm "Windows heeft uw pc beschermd"? Klik op **Meer informatie** → **Toch uitvoeren**.

## Wat kan het?

- Pagina's per categorie: NPC, Locatie, Item, Sessie, Lore, Overig, elk met een eigen **sjabloon**.
- Linken met `[[Titel]]` of `[[Titel|andere tekst]]`, of kies een pagina uit de lijst met **🔗 Verwijzen naar…** (Ctrl+K).
- Rode link = pagina bestaat nog niet: één klik en hij is aangemaakt.
- **Wie verwijst hierheen?** onder elke pagina.
- Titel veranderd? Links in andere pagina's gaan mee.
- Zoeken in titels en tekst, filter op categorie.
- **PDF** van je hele codex: voorblad, inhoudsopgave met paginanummers, grote letters.
- Verwijderen gaat naar de prullenbak. Nederlands en Engels. Draagbaar.
- Elke pagina is een gewoon tekstbestand (`.md`) in je codex-map: leesbaar in Kladblok, makkelijk te back-uppen.

Snelgids: [Nederlands](DraveCodex-Snelgids.pdf) · [English](DraveCodex-QuickGuide.pdf)

## Vanaf de broncode

Rust (stable), met WebView2 (via `wry`/`tao`). Het scherm staat in `src/codex.html`. Bouwen: `cargo build --release --target x86_64-pc-windows-gnu` en zet `WebView2Loader.dll` (uit `webview2-com-sys`) naast de exe.

## Licentie

Vrije software onder de **GNU GPL v3.0** (zie [LICENSE](LICENSE)). Gemaakt door **Dravenlock** (Roger & Claudio). Donaties welkom, nooit verplicht.
