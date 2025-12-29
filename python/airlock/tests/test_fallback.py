"""Tests for fallback client."""

import pytest
from unittest.mock import MagicMock, patch

from airlock.fallback import FallbackClient
from airlock.retry import RetryConfig
from airlock.client import AirlockError
from airlock.types import ChatResponse, ChatChoice, Message, Usage


@pytest.fixture
def mock_response():
    """Sample chat completion response."""
    return ChatResponse(
        id="chatcmpl-123",
        object="chat.completion",
        created=1677652288,
        model="gpt-4",
        choices=[
            ChatChoice(
                index=0,
                message=Message(role="assistant", content="Hello!"),
                finish_reason="stop",
            )
        ],
        usage=Usage(prompt_tokens=9, completion_tokens=12, total_tokens=21),
    )


class TestFallbackClient:
    """Tests for FallbackClient."""

    def test_success_on_first_model(self, mock_response):
        """Test that first model success returns immediately."""
        with patch("airlock.fallback.AirlockClient") as MockClient:
            mock_client = MagicMock()
            mock_client.chat.return_value = mock_response
            MockClient.return_value = mock_client

            client = FallbackClient(
                base_url="http://localhost:8080",
                api_key="sk-test",
                fallback_models=["gpt-3.5-turbo", "claude-3-sonnet"],
                retry_config=RetryConfig(max_retries=0),
            )

            response = client.chat(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello"}],
            )

            assert response.id == "chatcmpl-123"
            assert mock_client.chat.call_count == 1

    def test_fallback_on_error(self, mock_response):
        """Test that fallback model is tried on error."""
        with patch("airlock.fallback.AirlockClient") as MockClient:
            mock_client = MagicMock()
            # First call fails, second succeeds
            mock_client.chat.side_effect = [
                AirlockError("Model unavailable", status_code=503),
                mock_response,
            ]
            MockClient.return_value = mock_client

            fallback_called = []

            def on_fallback(from_model, to_model, exc):
                fallback_called.append((from_model, to_model))

            client = FallbackClient(
                base_url="http://localhost:8080",
                api_key="sk-test",
                fallback_models=["gpt-3.5-turbo"],
                retry_config=RetryConfig(max_retries=0),
                on_fallback=on_fallback,
            )

            response = client.chat(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello"}],
            )

            assert response.id == "chatcmpl-123"
            assert mock_client.chat.call_count == 2
            assert fallback_called == [("gpt-4", "gpt-3.5-turbo")]

    def test_all_models_fail(self):
        """Test that error is raised when all models fail."""
        with patch("airlock.fallback.AirlockClient") as MockClient:
            mock_client = MagicMock()
            mock_client.chat.side_effect = AirlockError("Error", status_code=500)
            MockClient.return_value = mock_client

            client = FallbackClient(
                base_url="http://localhost:8080",
                api_key="sk-test",
                fallback_models=["gpt-3.5-turbo", "claude-3-sonnet"],
                retry_config=RetryConfig(max_retries=0),
            )

            with pytest.raises(AirlockError):
                client.chat(
                    model="gpt-4",
                    messages=[{"role": "user", "content": "Hello"}],
                )

            # Should try all 3 models
            assert mock_client.chat.call_count == 3

    def test_deduplicates_models(self, mock_response):
        """Test that duplicate models are not tried twice."""
        with patch("airlock.fallback.AirlockClient") as MockClient:
            mock_client = MagicMock()
            mock_client.chat.side_effect = [
                AirlockError("Error", status_code=500),
                mock_response,
            ]
            MockClient.return_value = mock_client

            client = FallbackClient(
                base_url="http://localhost:8080",
                api_key="sk-test",
                # gpt-4 is also the primary model, should not retry it
                fallback_models=["gpt-4", "gpt-3.5-turbo"],
                retry_config=RetryConfig(max_retries=0),
            )

            response = client.chat(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello"}],
            )

            assert response.id == "chatcmpl-123"
            # Should only try gpt-4 once, then gpt-3.5-turbo
            assert mock_client.chat.call_count == 2

    def test_context_manager(self):
        """Test that client works as context manager."""
        with patch("airlock.fallback.AirlockClient") as MockClient:
            mock_client = MagicMock()
            MockClient.return_value = mock_client

            with FallbackClient(
                base_url="http://localhost:8080",
                api_key="sk-test",
            ) as client:
                assert client is not None

            mock_client.close.assert_called_once()
