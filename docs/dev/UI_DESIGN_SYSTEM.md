# Дизайн-система Mech-Comm Reactor Bay

## Направление

Интерфейс должен ощущаться как бортовой инструмент, а не как декоративный sci-fi HUD.
Основа — матовый iron/graphite, стальные рамки, квадратная аппаратная геометрия,
моноширинная телеметрия и heat-orange акценты. Интерфейс напоминает панель
управления мехом, но декор не конкурирует с состоянием voice pipeline.

Приоритет внимания:

1. Две главные compound-кнопки: связь и command output.
2. Цепочка `MIC → VAD → STT → KEY` в правой части command deck.
3. Voice Input monitor и журнал событий.
4. Настройки, command profile и OBS setup в правом сайдбаре.
5. Session readouts и общий итог состояния в status bar.

## Токены

Базовые токены: `crates/presentation_tauri/ui/src/design-system.css`.
Финальная тема и component overrides: `crates/presentation_tauri/ui/src/reactor-bay.css`.

Токены разделены на три слоя:

- primitive — палитра, размеры, типографика и motion;
- semantic — surface, text, action, success, warning, danger;
- component — button, input, panel, indicator.

Новые и изменяемые компоненты используют semantic/component tokens. Старые имена
CSS variables временно работают как compatibility aliases; физические цвета и
материалы темы централизованы в `reactor-bay.css`.

### Цветовые роли

| Роль | Назначение |
|---|---|
| Iron / graphite | canvas, панели и controls |
| Steel | аппаратные рамки, разделители и неактивные состояния |
| Heat orange | operational actions, навигация, focus и waveform |
| Phosphor green | только подтверждённый working/nominal state |
| Signal red | stop, fault, destructive action и ошибка |

Цвет не является единственным носителем состояния: используются подпись, lamp,
форма границы или status marker.

### Типографика

- Display: `Bahnschrift SemiCondensed` — заголовки и actions.
- UI: `Segoe UI Variable` — формы и читаемый текст.
- Mono: `Cascadia Mono` — телеметрия, labels и значения.

Uppercase применяется для коротких приборных labels. Описания и длинный текст
остаются в обычном регистре.

## Компоненты

### Кнопки

- Две главные compound-кнопки имеют высоту `56 px`: action label находится сверху,
  lamp и текст текущего состояния — внутри той же кнопки снизу.
- `START COMMS` использует green, `STOP COMMS` — red, `VOICE ARMED` — heat orange.
- Sidebar actions используют полную подпись и уточняющий secondary label.
- Disabled control остаётся читаемым, теряет насыщенность и получает
  `not-allowed` cursor.
- Hover, active и `focus-visible` не меняют размеры элемента.

### Индикаторы

- Lamp всегда сопровождается короткой текстовой подписью.
- Green означает подтверждённую готовность или активность.
- Heat orange означает ожидание, standby или незавершённый участок pipeline.
- Red означает fault.
- Off не светится и использует нейтральный graphite.

### Формы и секции

- Высота input/select — `36 px`.
- Label видим постоянно; placeholder не заменяет label.
- Disclosure section использует native `button` и `aria-expanded`.
- Focus ring — двухконтурный amber, видимый на любой cockpit surface.

### Модальные окна

- Используется native `<dialog>` с системным focus management.
- Scrim отделяет задачу от фоновой телеметрии.
- Заголовок, прокручиваемое содержимое и footer действий визуально разделены.
- `Escape`, явная кнопка закрытия и клик по scrim дают одинаковый результат.

## Компоновка

Command deck состоит из короткого логотипа `MECH-COMM`, двух compound-кнопок и
правого блока pipeline. Полное имя `MECH-COMM: TACTICAL COMBAT CONSOLE`
используется только в titlebar; под логотипом стоит `COMBAT VOICE LINK`.

Voice Input monitor размещается отдельной узкой полосой над `COMBAT EVENT LOG`.
Settings — вторичная collapsible-панель справа; `OBS SETUP` находится сразу под
`ADVANCED SETTINGS`. Нижняя status bar заканчивается итогом
`ALL SYSTEMS NOMINAL` или `SYSTEM FAULT`.

OBS Operator Dock использует ту же Reactor Bay систему, но остаётся минимальным:
небольшой brand-lockup, две compound-кнопки, waveform и Event Log. Состояние
соединения встроено в brand-зону; отдельные pipeline indicators, readouts и
status bar в dock не дублируются. Исходники dock-темы находятся в
`web/obs-dock/`.

На узком окне command deck переходит на две строки. Settings сохраняет
предсказуемую ширину и может быть свёрнут. При малой высоте уменьшаются только
вертикальные отступы, а не размеры текста или controls.

## Accessibility и motion

- Все actions реализуются native interactive elements.
- Для toggle controls задаётся `aria-pressed`, для секций — `aria-expanded`.
- Минимальный contrast: `4.5:1` для текста и `3:1` для control boundaries.
- `prefers-contrast: more` усиливает границы и secondary text.
- `prefers-reduced-motion: reduce` отключает декоративные transitions и glow.
- Порядок Tab следует визуальному порядку: titlebar → command deck → filters →
  log → settings → status-independent modal controls.
