# UI mockups (HTML previews)

Эти HTML-файлы — **быстрые визуальные превью** стиля интерфейса в духе кокпита/приборной панели (MechWarrior / боевые мехи). После перехода UI на **Tauri + React** именно эти CSS-макеты служат прямым источником стиля: `variant1-retro-cockpit.html` портирован в `crates/presentation_tauri/ui/src/cockpit.css` (палитра и раскладка Top/Side/Central перенесены 1:1). Остальные варианты остаются альтернативными превью.

## Открыть

- Для сравнения новых вариантов откройте [`concept-gallery.html`](concept-gallery.html).
- Откройте любой файл в браузере двойным кликом.
- Или из терминала:

```powershell
start .\docs\ui-mockups\variant1-retro-cockpit.html
start .\docs\ui-mockups\variant2-neuro-hud.html
start .\docs\ui-mockups\variant3-atlas-industrial.html
start .\docs\ui-mockups\variant4-tactical-crt.html
start .\docs\ui-mockups\variant5-glass-avionics.html
start .\docs\ui-mockups\variant6-atlas-assault-station.html
start .\docs\ui-mockups\variant7-battletech-field-computer.html
start .\docs\ui-mockups\concept-gallery.html
```

## Варианты

- **Variant 1 — Retro Cockpit (Star League Era)**: `variant1-retro-cockpit.html`
  - Акцент на «физические» кнопки, шильдики, лампочки, тёплый янтарный/зелёный.
  - Хорошо ложится на текущую компоновку приложения (Top / Side / Central).
- **Variant 2 — Neuro-HUD (Clan Tech)**: `variant2-neuro-hud.html`
  - Холодный неон (cyan/green), тонкие линии и «HUD»-плашки.
  - Подходит, если хотите современный минимализм без ощущения «железа».
- **Variant 3 — ATLAS Industrial (Inner Sphere)**: `variant3-atlas-industrial.html`
  - Тяжёлые рамки, hazard-лейблы, сегментные индикаторы, приборные «метры».
  - Максимально «индустриальный» и «авиатехнический» вайб.
- **Variant 4 — Tactical CRT / Command Center**: `variant4-tactical-crt.html`
  - Зелёный «фосфорный» терминал, тактическая сетка, жёсткая консольная эстетика.
  - Хороший вариант, если нужен vibe военного терминала и бортового компьютера.
- **Variant 5 — Glass Avionics / Dropship Ops**: `variant5-glass-avionics.html`
  - Более чистые стеклянные панели, холодные синие акценты и высокий приоритет читаемости.
  - Подходит, если хочется cockpit-стиль без чрезмерной «грязной» индустриальности.
- **Variant 6 — Atlas Assault Station**: `variant6-atlas-assault-station.html`
  - Ещё более тяжёлый `Atlas`-вариант: штурмовой кокпит, массивные модули, больше warning-энергии.
  - Подходит, если хочется прям ощущение assault-mech кабины, а не просто индустриального терминала.
- **Variant 7 — BattleTech Field Computer**: `variant7-battletech-field-computer.html`
  - Полевой командно-технический терминал: утилитарный, табличный, менее “кокпитовый”, но очень функциональный.
  - Хороший вариант, если интерфейс должен ощущаться как инструмент офицера/техника, а не как HUD пилота.
- **Variant 8 — Star League Flight Deck**: `variant8-star-league-flight-deck.html`
  - Светлая ретро-авионика: кремовый металл, navy-экраны, оранжевые safety accents.
  - Подходит для чистого «аппаратного» cockpit без привычного тотального dark mode.
- **Variant 9 — Reactor Control Bay**: `variant9-reactor-control-bay.html`
  - Тяжёлая силовая панель с thermal gauges и voice pipeline как энергосхемой.
  - Подходит для максимально ощутимого assault-mech интерфейса.
  - Applied-мокап на реальной структуре приложения: `variant9-reactor-bay-current-ui.html`.
- **Variant 10 — Command Holotable**: `variant10-command-holotable.html`
  - Командирская панель с tactical scope, cyan/amber телеметрией и центральным приказом.
  - Подходит для более чистого high-tech cockpit с сильным центром внимания.
- **Variant 11 — Frontier Salvage Cockpit**: `variant11-frontier-salvage-cockpit.html`
  - Полевой refit: olive panels, аналоговые приборы, CRT и ремонтные шильдики.
  - Подходит, если хочется наиболее характерной и «обжитой» кабины меха.

