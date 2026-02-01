#!/usr/bin/env python3
"""Экспериментальный скрипт: пары слов и схожесть по sentence-transformers.

Запуск из корня проекта:
    python scripts/sentence_transformers_similarity_pairs.py

    # Другая модель:
    python scripts/sentence_transformers_similarity_pairs.py --model sentence-transformers/paraphrase-multilingual-mpnet-base-v2

Требования:
    pip install sentence-transformers numpy

Модель по умолчанию: paraphrase-multilingual-MiniLM-L12-v2 (та же, что в приложении).
При первом запуске скачивается автоматически (~400 MB).
"""
import sys
import argparse
from pathlib import Path

# Добавляем корень проекта в PYTHONPATH
_root = Path(__file__).resolve().parent.parent
if str(_root) not in sys.path:
    sys.path.insert(0, str(_root))

# Пары слов для расчёта схожести (те же, что в navec_similarity_pairs.py и fasttext_similarity_pairs.py)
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

DEFAULT_MODEL = "paraphrase-multilingual-mpnet-base-v2"


def main():
    parser = argparse.ArgumentParser(
        description="Схожесть пар слов по sentence-transformers (косинус)"
    )
    parser.add_argument(
        "--model",
        "-m",
        default=DEFAULT_MODEL,
        help="Имя модели sentence-transformers (по умолчанию: %s)" % DEFAULT_MODEL,
    )
    args = parser.parse_args()

    try:
        from src.infrastructure.embeddings.embedding_service import EmbeddingService
    except ImportError:
        print("Ошибка: не удалось импортировать EmbeddingService.", file=sys.stderr)
        print("Установите: pip install sentence-transformers", file=sys.stderr)
        sys.exit(1)

    print(f"Загрузка модели sentence-transformers: {args.model}...")
    try:
        service = EmbeddingService(
            model_name=args.model,
            cache_embeddings=True,
        )
    except Exception as e:
        print(f"Ошибка загрузки модели: {e}", file=sys.stderr)
        sys.exit(1)

    print()
    print("Пары слов и схожесть (sentence-transformers, косинус):")
    print("-" * 50)

    for w1, w2 in WORD_PAIRS:
        emb1 = service.get_embedding(w1)
        emb2 = service.get_embedding(w2)
        sim = service.compute_similarity(emb1, emb2)
        # Приводим к [0, 1] для единообразия с другими скриптами
        sim_clamped = max(0.0, sim)
        print(f"  {w1!r}  <->  {w2!r}  =>  {sim_clamped:.4f}")

    print("-" * 50)
    print("Готово.")


if __name__ == "__main__":
    main()
