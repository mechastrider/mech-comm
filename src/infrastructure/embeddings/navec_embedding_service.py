"""Navec word-level embedding service for phrase similarity."""
from pathlib import Path
from typing import List, Dict, Optional
import re
import logging
import threading
import numpy as np

logger = logging.getLogger(__name__)

try:
    from navec import Navec
    HAS_NAVEC = True
except ImportError:
    HAS_NAVEC = False
    Navec = None

# URL и имя файла модели Navec по умолчанию
NAVEC_MODEL_FILENAME = "navec_hudlit_v1_12B_500K_300d_100q.tar"
NAVEC_MODEL_URL = (
    "https://storage.yandexcloud.net/natasha-navec/packs/"
    + NAVEC_MODEL_FILENAME
)
NAVEC_EMBEDDING_DIM = 300


def _default_model_path() -> Path:
    """Путь к модели по умолчанию: рядом с пакетом embeddings или в текущей директории."""
    pkg_dir = Path(__file__).resolve().parent
    candidate = pkg_dir / NAVEC_MODEL_FILENAME
    if candidate.exists():
        return candidate
    candidate = Path(".").resolve() / NAVEC_MODEL_FILENAME
    if candidate.exists():
        return candidate
    return pkg_dir / NAVEC_MODEL_FILENAME


def _download_navec_model(dest: Path) -> Path:
    """Скачать модель Navec в указанный путь."""
    import urllib.request
    logger.info("Downloading Navec model from %s...", NAVEC_MODEL_URL)
    urllib.request.urlretrieve(NAVEC_MODEL_URL, str(dest))
    logger.info("Navec model saved to %s", dest)
    return dest


def _tokenize(text: str) -> List[str]:
    """Токенизировать текст в список слов."""
    text_lower = text.lower().strip()
    cleaned = re.sub(r"[^\w\s]", " ", text_lower)
    return [w for w in cleaned.split() if w]


class NavecEmbeddingService:
    """Сервис word-level эмбеддингов на основе Navec.

    Для фраз используется усреднение векторов слов (mean pooling).
    Интерфейс совместим с EmbeddingService: get_embedding, get_embeddings_batch,
    compute_similarity.
    """

    def __init__(
        self,
        model_path: Optional[Path] = None,
        cache_embeddings: bool = True,
        download_if_missing: bool = True,
    ):
        """Инициализация.

        Args:
            model_path: Путь к файлу модели Navec (.tar). Если None — используется
                путь по умолчанию. Если файла нет и download_if_missing=True — скачивается.
            cache_embeddings: Кэшировать вычисленные эмбеддинги.
            download_if_missing: Скачать модель при первом обращении, если файла нет.
        """
        if not HAS_NAVEC:
            raise ImportError(
                "navec not installed. Install with: pip install navec"
            )

        self._cache_embeddings = cache_embeddings
        self._download_if_missing = download_if_missing
        self._model_path: Optional[Path] = None
        self._navec = None
        self._lock = threading.Lock()
        self._cache: Dict[str, np.ndarray] = {}

        if model_path is not None:
            self._model_path = Path(model_path)
        else:
            self._model_path = _default_model_path()

        logger.info(
            "NavecEmbeddingService initialized (model_path=%s, download_if_missing=%s)",
            self._model_path,
            download_if_missing,
        )

    def _load_model(self) -> None:
        """Загрузить модель Navec. Вызывать при удержании self._lock."""
        if self._navec is not None:
            return
        path = self._model_path
        if path is None:
            path = _default_model_path()
        if not path.exists() and self._download_if_missing:
            _download_navec_model(path)
        if not path.exists():
            raise FileNotFoundError(
                f"Navec model not found: {path}. "
                f"Download from {NAVEC_MODEL_URL} or set command_analyzer.navec_model_path."
            )
        logger.info("Loading Navec model from %s...", path)
        self._navec = Navec.load(str(path))
        logger.info("Navec model loaded")

    def get_embedding(self, text: str) -> np.ndarray:
        """Получить эмбеддинг для текста (фразы).

        Для фразы возвращается среднее эмбеддингов слов. Если ни одного слова
        нет в словаре Navec, возвращается нулевой вектор.

        Args:
            text: Входной текст (слово или фраза).

        Returns:
            Вектор эмбеддинга размерности NAVEC_EMBEDDING_DIM.
        """
        text = text.lower().strip()
        with self._lock:
            if self._cache_embeddings and text in self._cache:
                return self._cache[text].copy()
            self._load_model()
            emb = self._phrase_embedding_impl(text)
            if self._cache_embeddings:
                self._cache[text] = emb.copy()
            return emb

    def _phrase_embedding_impl(self, phrase: str) -> np.ndarray:
        """Вычислить эмбеддинг фразы (mean pooling). Без блокировки."""
        words = _tokenize(phrase)
        vectors: List[np.ndarray] = []
        for w in words:
            if w in self._navec:
                vectors.append(np.array(self._navec[w], dtype=np.float32))
        if not vectors:
            return np.zeros(NAVEC_EMBEDDING_DIM, dtype=np.float32)
        return np.mean(vectors, axis=0)

    def get_embeddings_batch(self, texts: List[str]) -> List[np.ndarray]:
        """Получить эмбеддинги для списка текстов.

        Args:
            texts: Список текстов.

        Returns:
            Список векторов эмбеддингов.
        """
        if not texts:
            return []
        normalized = [t.lower().strip() for t in texts]
        with self._lock:
            self._load_model()
            result: List[np.ndarray] = []
            for text in normalized:
                if self._cache_embeddings and text in self._cache:
                    result.append(self._cache[text].copy())
                else:
                    emb = self._phrase_embedding_impl(text)
                    if self._cache_embeddings:
                        self._cache[text] = emb.copy()
                    result.append(emb)
        return result

    def compute_similarity(
        self,
        embedding1: np.ndarray,
        embedding2: np.ndarray,
    ) -> float:
        """Косинусное сходство между двумя векторами.

        Отрицательные значения обрезаются до 0.0 (для совместимости с confidence).

        Args:
            embedding1: Первый вектор.
            embedding2: Второй вектор.

        Returns:
            Значение в диапазоне [0.0, 1.0].
        """
        norm1 = np.linalg.norm(embedding1)
        norm2 = np.linalg.norm(embedding2)
        if norm1 < 1e-10 or norm2 < 1e-10:
            return 0.0
        sim = float(np.dot(embedding1, embedding2) / (norm1 * norm2))
        return max(0.0, sim)
