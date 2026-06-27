# OBS-интеграция MechComm

Документ описывает **operator dock** — панель для стримера в OBS Custom Browser Dock. Зрительский overlay на сцене пока **не реализован** (см. [Идеи на будущее](#идеи-на-будущее)).

## Operator dock

Панель видна **только вам** в интерфейсе OBS (Custom Browser Dock), не попадает в трансляцию.

### Содержимое

- **START COMMS / STOP COMMS** — запуск и остановка пайплайна
- **VOICE ARMED / MUTED** — голосовой канал в игру
- **Waveform** — осциллограф (уровень микрофона + VAD), как в десктопном `AudioScope`
- **Event log** — журнал с фильтрами категорий; в dev-режиме клик по `[Final]` сохраняет STT problem report

### Установка в OBS

1. В MechComm: кнопка **OBS** → вкладка **Setup** → включить сервер → **Save**
2. Скопировать URL вида `http://127.0.0.1:17878/dock`
3. OBS → **Docks** → **Custom Browser Docks** → **+**
4. Вставить URL (**127.0.0.1**, не `localhost` — у OBS иногда проблемы с DNS)
5. Потянуть границы дока; для вертикальной полоски удобны ~280×720 или ~320×900 px

### Настройки (config.yaml → `obs_overlay`)

| Поле | По умолчанию | Описание |
|------|--------------|----------|
| `enabled` | `false` | Локальный HTTP/WS сервер |
| `listen_port` | `17878` | Порт (comm-relay использует 17877) |
| `layout` | `auto` | `auto` / `vertical` / `horizontal` |
| `density` | `normal` | `normal` / `compact` |
| `log_mode` | `mirror_app` | Режим журнала (см. ниже) |
| `max_events` | `50` | Макс. строк в снимке для dock |
| `font_size_px` | `12` | Базовый размер шрифта |

#### Режимы журнала (`log_mode`)

- **`mirror_app`** — те же фильтры, что в десктопном Event Log (`ui.event_log_filter`)
- **`stream`** — только `final_text`, команды (`command_*`), ошибки; без audio/speech/partial
- **`debug`** — все категории

Фильтрация выполняется **на сервере** при сборке snapshot.

### Адаптивная вёрстка

Dock использует CSS container queries на корневом `.dock`:

- **`layout: auto`** — при aspect-ratio > 1.15: управление и scope в верхней строке, лог снизу; иначе колонка: кнопки → scope → лог
- **`vertical` / `horizontal`** — явный override
- **`density: compact`** — меньше отступы и шрифт
- Узкая ширина (&lt; 220px) — кнопки столбиком

Рекомендуемые размеры дока в OBS:

| Ориентация | Ширина × высота |
|------------|-----------------|
| Вертикаль | 280×720, 320×900 |
| Горизонталь | 640×280, 800×320 |

Превью с теми же пресетами — в десктопе: **OBS → Appearance**.

### Протокол WebSocket (`/ws`)

Сообщения JSON с полем `type`:

**Сервер → клиент**

- `hello` — `{ config: ObsOverlayConfigDto }`
- `snapshot` — `{ payload: ObsDockSnapshotDto }`

**Клиент → сервер**

- `control` — `{ action, payload? }`
  - `start_listening`, `stop_listening`, `toggle_voice_input`
  - `persist_event_log_filter` — `{ filter: EventFilter }`
  - `report_stt_issue` — `{ event_id: number }`

При подключении клиент получает `hello` + полный `snapshot`. Далее сервер пушит `snapshot` при изменении `revision` (~30 Hz при Running, ~4 Hz при Idle).

### HTTP

| Путь | Назначение |
|------|------------|
| `GET /dock` | HTML operator dock |
| `GET /dock/*` | CSS/JS |
| `GET /api/overlay/config` | appearance config (JSON) |

### Безопасность

Сервер слушает только **`127.0.0.1`**. Токен не используется: доступ ограничен локальной машиной. Не пробрасывайте порт наружу без отдельной аутентификации.

### Статика

Исходники: [`web/obs-dock/`](../../web/obs-dock/). В release вшиваются через `rust-embed` в `presentation_tauri`.

---

## Идеи на будущее

### Зрительский HUD (Browser Source на сцене)

**Не реализован.** Возможный сценарий:

- Прозрачный фон, без кнопок управления
- Waveform + последняя выполненная команда (или короткий лог в `log_mode: stream`)
- Отдельный URL `/overlay` с read-only WS

**Почему отложено:** на стриме обычно не нужен полный операторский интерфейс; риск случайно показать лишний debug-текст; отдельный UX и тестирование прозрачности в OBS.

### Связанные материалы

- CommRelay overlay skill: layout-правила для OBS Browser Source (очередь сообщений, fade, container sizing)
- Десктоп: `TopControls`, `EventLog`, `AudioScope` — эталон поведения dock
