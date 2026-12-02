# command-reference Specification

## Purpose

Позволяет изучить голосовые команды активного игрового профиля перед игрой: найти действие, прочитать фразы и понять привязки клавиш без выполнения команд.

## Requirements

### Requirement: Dedicated reference screen
Система SHALL показывать справочник во всей рабочей области главного окна, сохраняя системный заголовок и статус приложения. Возврат SHALL восстанавливать консоль и фокус на кнопке открытия.

#### Scenario: Open and return
- **WHEN** пользователь открывает справочник и затем нажимает Назад или Escape без открытого диалога
- **THEN** справочник заменяет консоль, а возврат восстанавливает консоль и фокус без изменения состояния голосового конвейера

### Requirement: Browse and search commands
Система SHALL показывать разделы, действия и подробности выбранного действия. Поиск SHALL охватывать весь каталог, включая фразы, идентификаторы и клавиши. Список и подробности SHALL прокручиваться независимо при видимом поиске.

#### Scenario: Search another category
- **WHEN** пользователь ищет фразу из другого раздела
- **THEN** подходящие действия отображаются независимо от ранее выбранного раздела; пустой результат предлагает очистить запрос

### Requirement: Faithful command details
Система SHALL показывать фразы и действия из каталога, сохранять структуру sequence/one_of, различать combo и последовательность действий. Для subject_directive SHALL позволять выбрать совместимого адресата и показать пример с его клавишей перед приказом. Просмотр SHALL не выполнять команды.

#### Scenario: Select an addressee
- **WHEN** пользователь меняет адресата приказа
- **THEN** пример и порядок клавиш обновляются из каталога; несовместимые адресаты не предлагаются, альтернативные фразы доступны

#### Scenario: Composite and system commands
- **WHEN** выбрана составная команда, удержание, сочетание или системное действие
- **THEN** их смысл отображается без превращения альтернатив в последовательность и без отправки клавиш

### Requirement: Session continuity and catalog lifecycle
Система SHALL сохранять запрос, выбор и прокрутку при уходе и возврате в тот же каталог в текущем запуске. Смена профиля, его поколения или языка SHALL сбрасывать устаревший просмотр. Загрузка и ошибка SHALL отображаться с возможностью повторной попытки; поздний ответ старого запроса SHALL не заменять актуальный каталог.

#### Scenario: Return to unchanged profile
- **WHEN** пользователь возвращается в справочник без смены или перезагрузки профиля
- **THEN** запрос, выбор и позиции прокрутки сохраняются

#### Scenario: Reload or failed catalog request
- **WHEN** профиль изменяется или запрос каталога завершается ошибкой
- **THEN** старый каталог не отображается как актуальный; доступны состояние загрузки либо ошибка и повторная попытка

### Requirement: Keyboard and narrow layouts
Система SHALL поддерживать RU/EN, видимый клавиатурный фокус и доступные названия элементов. При узкой рабочей области список и детали SHALL оставаться читаемыми без горизонтальной прокрутки страницы.

#### Scenario: Keyboard navigation
- **WHEN** пользователь открывает справочник клавиатурой
- **THEN** поиск получает фокус, команды доступны через Tab и Enter, а скрытая консоль не участвует в навигации

### Requirement: Searchable mod attribution
The reference SHALL show optional profile-authored mod names in command rows and details and include them in search. Nested commands and directives SHALL inherit the nearest nonempty mod name unless they specify their own.

#### Scenario: Find commands by mod
- **WHEN** a player searches for a mod name in either catalog language
- **THEN** matching commands show their mod attribution and retain their existing phrases and actions

#### Scenario: Open a mod page
- **WHEN** a selected command's mod has bundled platform URLs
- **THEN** its attribution shows a keyboard-accessible icon link named for each platform, opening the corresponding URL in the system browser
