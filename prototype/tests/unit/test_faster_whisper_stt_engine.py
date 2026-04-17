"""Unit tests for FasterWhisperSTTEngine with mocked faster_whisper."""
import threading
from unittest.mock import MagicMock, patch

import pytest


@pytest.fixture
def mock_faster_whisper():
    fake_seg = MagicMock()
    fake_seg.text = "  test phrase  "
    fake_seg.avg_logprob = -0.2
    fake_seg.words = []

    fake_model = MagicMock()
    fake_model.transcribe.return_value = (iter([fake_seg]), MagicMock())

    mock_fw = MagicMock()
    mock_fw.WhisperModel.return_value = fake_model
    return mock_fw, fake_model


def test_finalize_utterance_invokes_callback(mock_faster_whisper):
    mock_fw, fake_model = mock_faster_whisper
    received = []
    done = threading.Event()

    def cb(result):
        received.append(result)
        done.set()

    with patch(
        "src.infrastructure.stt.faster_whisper_stt_engine.faster_whisper", mock_fw
    ):
        from src.infrastructure.stt.faster_whisper_stt_engine import FasterWhisperSTTEngine

        eng = FasterWhisperSTTEngine(
            model="tiny", device="cpu", compute_type="int8", language="en"
        )
        eng.start_streaming(cb)
        pcm = b"\x01\x00" * 2000
        eng.process_audio_chunk(pcm)
        eng.finalize_utterance()
        assert done.wait(timeout=5.0), "callback not invoked"
        eng.stop_streaming()

    assert len(received) == 1
    assert received[0].text == "test phrase"
    assert received[0].is_final is True
    fake_model.transcribe.assert_called()


def test_finalize_skips_short_utterance(mock_faster_whisper):
    mock_fw, fake_model = mock_faster_whisper
    received = []

    def cb(result):
        received.append(result)

    with patch(
        "src.infrastructure.stt.faster_whisper_stt_engine.faster_whisper", mock_fw
    ):
        from src.infrastructure.stt.faster_whisper_stt_engine import FasterWhisperSTTEngine

        eng = FasterWhisperSTTEngine(
            model="tiny", device="cpu", compute_type="int8", language="en"
        )
        eng.start_streaming(cb)
        eng.process_audio_chunk(b"\x00\x00" * 100)
        eng.finalize_utterance()
        eng.stop_streaming()

    assert received == []
    fake_model.transcribe.assert_not_called()
