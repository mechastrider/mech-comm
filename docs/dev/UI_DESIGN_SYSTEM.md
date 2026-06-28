# Дизайн-система Mech-Comm Cockpit MK II

## Направление

Интерфейс должен ощущаться как бортовой инструмент, а не как декоративный sci-fi HUD.
Основа — матовый graphite, аппаратная геометрия, моноширинная телеметрия и редкие
световые акценты. Декор не должен конкурировать с состоянием voice pipeline.

Приоритет внимания:

1. Запуск или остановка связи.
2. Состояние command output (`ARMED` / `MUTED`).
3. Цепочка `MIC → VAD → STT → INP`.
4. Журнал событий.
5. Настройки и вторичные действия.

## Токены

Source of truth: `crates/presentation_tauri/ui/src/design-system.css`.

Токены разделены на три слоя:

- primitive — палитра, размеры, типографика и motion;
- semantic — surface, text, action, success, warning, danger;
- component — button, input, panel, indicator.

Новые и изменяемые компоненты используют semantic/component tokens. Старые имена
CSS variables временно работают как compatibility aliases; новые hardcoded-цвета
в component styles не добавляются.

### Цветовые роли

| Роль | Назначение |
|---|---|
| Graphite | canvas, панели, controls и границы |
| Amber | навигация, focus, выбранный пункт и вспомогательное действие |
| Phosphor green | только работающий тракт, successful state и `ARMED` |
| Signal red | stop, fault, destructive action и ошибка |
| Cyan | нейтральная техническая информация |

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

- Базовая высота — `36 px`, крупная интерактивная область обеспечивается
  окружающим control bank.
- Primary operational action использует green для `START` и red для `STOP`.
- Amber reserved action — настройка или переход к вспомогательному модулю.
- Disabled control остаётся читаемым, теряет насыщенность и получает
  `not-allowed` cursor.
- Hover, active и `focus-visible` не меняют размеры элемента.

### Индикаторы

- Lamp всегда сопровождается короткой текстовой подписью.
- Green означает подтверждённую готовность или активность.
- Amber означает ожидание, standby или muted.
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

Верхняя зона разделена на command deck и signal chain. Event Log — основной
рабочий viewport. Settings — вторичная collapsible-панель справа. Нижняя status
bar предназначена только для компактных session readouts.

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
