"""Embeddings infrastructure module."""
from src.infrastructure.embeddings.embedding_service import EmbeddingService
from src.infrastructure.embeddings.navec_embedding_service import (
    NavecEmbeddingService,
    HAS_NAVEC,
    NAVEC_MODEL_FILENAME,
    NAVEC_MODEL_URL,
)

__all__ = [
    "EmbeddingService",
    "NavecEmbeddingService",
    "HAS_NAVEC",
    "NAVEC_MODEL_FILENAME",
    "NAVEC_MODEL_URL",
]
