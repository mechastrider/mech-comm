#!/usr/bin/env python3
"""Экспериментальный скрипт: пары слов и схожесть по Gensim (Word2Vec/FastText).

Запуск из корня проекта:
    python scripts/fasttext_similarity_pairs.py

    # С встроенной русской моделью (word2vec-ruscorpora-300, ~500 MB при первом запуске):
    python scripts/fasttext_similarity_pairs.py

    # С локальным файлом векторов (.vec или .bin Word2Vec):
    python scripts/fasttext_similarity_pairs.py path/to/vectors.vec

Требования:
    pip install gensim numpy

Модель по умолчанию: word2vec-ruscorpora-300 (русский Word2Vec из gensim-data).
В ней слова хранятся как word_POSTAG (Universal POS: огонь_NOUN, атаковать_VERB).
Скрипт подставляет теги автоматически, если слово без тега не найдено.
Локальный файл: .vec или .bin — обычные слова без тегов.
"""
import sys
import argparse
from pathlib import Path
from typing import Any

import numpy as np

# Добавляем корень проекта в PYTHONPATH
_root = Path(__file__).resolve().parent.parent
if str(_root) not in sys.path:
    sys.path.insert(0, str(_root))

# Пары слов для расчёта схожести (те же, что в navec_similarity_pairs.py)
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

# Модель из gensim-data по умолчанию (русский Word2Vec)
DEFAULT_GENSIM_MODEL = "word2vec-ruscorpora-300"

# У модели word2vec-ruscorpora-300 слова хранятся как word_POSTAG (Universal POS).
# Подставляем теги, если слово без тега не найдено.
POS_TAGS = ("NOUN", "VERB", "ADJ", "ADV", "NUM", "ADP", "PRON", "PART", "DET", "CCONJ", "SCONJ", "PROPN", "INTJ", "AUX", "PUNCT", "SYM", "X")


def cosine_similarity(v1: np.ndarray, v2: np.ndarray) -> float:
    """Косинусное сходство между двумя векторами. Отрицательные обрезаются до 0."""
    norm1 = np.linalg.norm(v1)
    norm2 = np.linalg.norm(v2)
    if norm1 < 1e-10 or norm2 < 1e-10:
        return 0.0
    sim = float(np.dot(v1, v2) / (norm1 * norm2))
    return max(0.0, sim)


def get_vector(wv: Any, word: str) -> np.ndarray | None:
    """Получить вектор слова; при отсутствии в словаре — None.

    Для word2vec-ruscorpora-300 слова в формате word_POSTAG (например огонь_NOUN).
    Сначала пробуем слово как есть, затем с тегами частей речи.
    """
    key = word.lower()
    try:
        return np.array(wv[key], dtype=np.float32)
    except KeyError:
        pass
    for tag in POS_TAGS:
        try:
            return np.array(wv[f"{key}_{tag}"], dtype=np.float32)
        except KeyError:
            continue
    return None


def main():
    parser = argparse.ArgumentParser(
        description="Схожесть пар слов по Gensim (Word2Vec/векторы, косинус)"
    )
    parser.add_argument(
        "model_path",
        nargs="?",
        default=None,
        help="Путь к файлу векторов (.vec или .bin). "
        "Пусто — загрузить модель из gensim-data: %s" % DEFAULT_GENSIM_MODEL,
    )
    args = parser.parse_args()

    try:
        import gensim.downloader as gapi
        from gensim.models import KeyedVectors
    except ImportError:
        print("Ошибка: пакет gensim не установлен.", file=sys.stderr)
        print("Установите: pip install gensim", file=sys.stderr)
        sys.exit(1)

    wv: Any
    if args.model_path:
        model_path = Path(args.model_path)
        if not model_path.exists():
            print(f"Ошибка: файл не найден: {model_path}", file=sys.stderr)
            sys.exit(1)
        path_str = str(model_path.resolve())
        print(f"Загрузка векторов из файла: {path_str}...")
        try:
            binary = path_str.endswith(".bin")
            wv = KeyedVectors.load_word2vec_format(path_str, binary=binary)
        except Exception as e:
            print(f"Ошибка загрузки файла: {e}", file=sys.stderr)
            sys.exit(1)
    else:
        print(f"Загрузка модели из gensim-data: {DEFAULT_GENSIM_MODEL}...")
        try:
            wv = gapi.load(DEFAULT_GENSIM_MODEL)
        except Exception as e:
            print(f"Ошибка загрузки модели: {e}", file=sys.stderr)
            sys.exit(1)

    print()
    print("Пары слов и схожесть (Gensim, косинус):")
    print("-" * 50)

    for w1, w2 in WORD_PAIRS:
        v1 = get_vector(wv, w1)
        v2 = get_vector(wv, w2)
        if v1 is None or v2 is None:
            sim = 0.0
            note = " (OOV)" if (v1 is None or v2 is None) else ""
        else:
            sim = cosine_similarity(v1, v2)
            note = ""
        print(f"  {w1!r}  <->  {w2!r}  =>  {sim:.4f}{note}")

    print("-" * 50)
    print("Готово.")


if __name__ == "__main__":
    main()
