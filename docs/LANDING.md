# Публикация лендинга Mech-Comm

Workflow **Landing page** упаковывает каталог `site/` и проверяет результат в Chromium. В pull request доступен артефакт `mech-comm-site`. При создании тега вида `v*.*.*` или ручном запуске через **Actions → Landing page → Run workflow** тот же артефакт отправляется на хостинг по FTP или FTPS. Слияние PR само по себе публикацию не запускает.

| Параметр Actions | Где задать | Назначение |
| --- | --- | --- |
| `LANDING_PUBLIC_URL` | Repository variable | Полный публичный HTTPS-адрес лендинга, включая подкаталог. Используется в canonical и ссылках предпросмотра. |
| `FTP_SERVER`, `FTP_USERNAME` | Variables или secrets | Сервер и пользователь FTP. |
| `FTP_PASSWORD` | Secret | Пароль FTP. |
| `FTP_PROTOCOL`, `FTP_PORT` | Variables | Протокол и порт хостинга. По умолчанию используются `ftp` и `21`. Для FTPS укажите `ftps` или `ftps-legacy` согласно настройкам сервера. |
| `FTP_REMOTE_DIR` | Variable | Каталог сайта относительно корня FTP-аккаунта. По умолчанию используется `/`. Для общего аккаунта укажите папку Mech-Comm. |

Параметры FTP также можно задать в окружении GitHub **landing**. Состояние синхронизации хранится в `.mech-comm-ftp-sync-state.json` в каталоге назначения.

Для локальной проверки подставьте адрес сайта. Каталог для результата должен быть новым.

```sh
node scripts/package-site.mjs https://example.org/mech-comm/ dist-landing
python3 -m http.server 8000 --bind 127.0.0.1 --directory dist-landing
```

В другом терминале запустите проверку опубликованной структуры.

```sh
cd scripts/landing
npm ci
npx playwright install chromium
node check-site.mjs http://127.0.0.1:8000/ https://example.org/mech-comm/
```
