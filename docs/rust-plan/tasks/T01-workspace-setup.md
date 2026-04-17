# T01 — Cargo workspace и пустые крейты

**Этап:** 1. Workspace и архитектурный каркас
**Ветка:** `rust/t01-workspace-setup`

## Цель

Поднять Rust workspace `mech-comm-rs/` с пустыми крейтами согласно
[`docs/RUST_ARCHITECTURE_DRAFT.md`](../../RUST_ARCHITECTURE_DRAFT.md).

## Область изменений

- Создать каталог `mech-comm-rs/`.
- Создать `mech-comm-rs/Cargo.toml` c `[workspace]` и `resolver = "2"`.
- Создать пустые крейты под `crates/`:
  - `domain` (lib)
  - `application` (lib)
  - `infrastructure` (lib)
  - `presentation_desktop` (lib)
  - `bootstrap` (bin)
- Добавить `rust-toolchain.toml` (stable).
- Добавить `.gitignore` (target/, *.lock опц., *.dll, *.pdb).
- Базовый `README.md` в `mech-comm-rs/` — ссылка на `docs/`.

## Не делаем

- Зависимости по фичам (serde, tokio, cpal, egui) — добавляются в соответствующих задачах.
- Никакой реальной логики внутри крейтов.

## Definition of Done

- [ ] `cargo build --workspace` проходит без ошибок.
- [ ] `cargo test --workspace` проходит (даже если тестов пока нет).
- [ ] `cargo fmt --all -- --check` проходит.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` проходит.
- [ ] Структура каталогов соответствует `RUST_ARCHITECTURE_DRAFT.md`.

## Подсказки

- В каждом lib-крейте — минимальный `lib.rs` с `//! crate docs` и одним `#[cfg(test)] mod tests`.
- В `bootstrap/src/main.rs` — просто `fn main() { println!("mech-comm bootstrap"); }`.
