#!/usr/bin/env python3
"""Экспериментальный скрипт: пары слов и схожесть по Navec.

Запуск из корня проекта:
    python scripts/navec_similarity_pairs.py

    # Указать путь к модели (.tar):
    python scripts/navec_similarity_pairs.py path/to/navec_hudlit_v1_12B_500K_300d_100q.tar

Требования:
    pip install navec
    Модель Navec (~50 MB): при первом запуске скачивается автоматически,
    либо положите .tar в src/infrastructure/embeddings/ или укажите путь аргументом.
"""
import sys
import argparse
from pathlib import Path

# Добавляем корень проекта в PYTHONPATH
_root = Path(__file__).resolve().parent.parent
if str(_root) not in sys.path:
    sys.path.insert(0, str(_root))

# Пары слов для расчёта схожести
WORD_PAIRS = [
    # Синонимы / близкие по смыслу
    ("огонь", "пламя"),
    ("атака", "наступление"),
    ("команда", "приказ"),
    ("отмена", "отменить"),
    ("первый", "один"),
    # Числительные
    ("первый", "второй"),
    ("второй", "третий"),
    # Известные ложноположительные (sentence-transformers)
    ("краше", "буст"),
    ("буст", "ускорение"),
    # Команды из пресета
    ("атакуй", "атака"),
    ("атаковать", "атака"),
    ("весь", "отряд"),
    ("открыть", "огонь"),
    ("прекратить", "огонь"),
    ("следуй", "мной"),
    ("ко", "мне"),
    # Случайные
    ("привет", "пока"),
    ("хорошо", "плохо"),
    ("день", "ночь"),
]


def main():
    parser = argparse.ArgumentParser(description="Схожесть пар слов по Navec")
    parser.add_argument(
        "model_path",
        nargs="?",
        default=None,
        help="Путь к файлу модели Navec (.tar). По умолчанию — авто-поиск/скачивание",
    )
    args = parser.parse_args()
    model_path = Path(args.model_path) if args.model_path else None

    try:
        from src.infrastructure.embeddings.navec_embedding_service import (
            NavecEmbeddingService,
        )
    except ImportError:
        print("Ошибка: не удалось импортировать NavecEmbeddingService.", file=sys.stderr)
        print("Установите navec: pip install navec", file=sys.stderr)
        sys.exit(1)

    print("Загрузка модели Navec...")
    try:
        service = NavecEmbeddingService(
            model_path=model_path,
            cache_embeddings=True,
            download_if_missing=True,
        )
    except Exception as e:
        print(f"Ошибка загрузки модели: {e}", file=sys.stderr)
        sys.exit(1)

    print()
    print("Пары слов и схожесть (Navec, косинус):")
    print("-" * 50)

    for w1, w2 in WORD_PAIRS:
        emb1 = service.get_embedding(w1)
        emb2 = service.get_embedding(w2)
        sim = service.compute_similarity(emb1, emb2)
        print(f"  {w1!r}  <->  {w2!r}  =>  {sim:.4f}")

    print("-" * 50)
    print("Готово.")


if __name__ == "__main__":
    main()
