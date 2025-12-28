"""Tests for Airlock client."""

import json
import pytest
from unittest.mock import MagicMock, patch, AsyncMock

from airlock.client import AirlockClient, AsyncAirlockClient, AirlockError
from airlock.types import ChatResponse, StreamChunk


@pytest.fixture
def mock_response_data():
    """Sample chat completion response."""
    return {
        "id": "chatcmpl-123",
        "object": "chat.completion",
        "created": 1677652288,
        "model": "gpt-4",
        "choices": [
            {
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "Hello! How can I help you today?",
                },
                "finish_reason": "stop",
            }
        ],
        "usage": {
            "prompt_tokens": 9,
            "completion_tokens": 12,
            "total_tokens": 21,
        },
    }


@pytest.fixture
def mock_stream_data():
    """Sample streaming response chunks."""
    return [
        'data: {"id":"chatcmpl-123","object":"chat.completion.chunk","created":1677652288,"model":"gpt-4","choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":null}]}',
        'data: {"id":"chatcmpl-123","object":"chat.completion.chunk","created":1677652288,"model":"gpt-4","choices":[{"index":0,"delta":{"content":"Hello"},"finish_reason":null}]}',
        'data: {"id":"chatcmpl-123","object":"chat.completion.chunk","created":1677652288,"model":"gpt-4","choices":[{"index":0,"delta":{"content":"!"},"finish_reason":null}]}',
        'data: {"id":"chatcmpl-123","object":"chat.completion.chunk","created":1677652288,"model":"gpt-4","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}',
        "data: [DONE]",
    ]


class TestAirlockClient:
    """Tests for synchronous client."""

    def test_client_builds_correct_headers(self):
        """Test that client builds correct authorization headers."""
        client = AirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-test-key",
        )

        headers = client._build_headers('{"test": "body"}')

        assert headers["Authorization"] == "Bearer sk-test-key"
        assert headers["Content-Type"] == "application/json"
        client.close()

    def test_client_builds_headers_with_signing(self):
        """Test that client adds signing headers when secret provided."""
        client = AirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-test-key",
            signing_secret="my-signing-secret",
        )

        headers = client._build_headers('{"test": "body"}')

        assert "X-Signature-Timestamp" in headers
        assert "X-Signature-Nonce" in headers
        assert "X-Signature" in headers
        client.close()

    def test_client_context_manager(self):
        """Test that client works as context manager."""
        with AirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-test-key",
        ) as client:
            assert client is not None

    @pytest.mark.httpx_mock(can_send_already_matched_responses=True)
    def test_chat_success(self, httpx_mock, mock_response_data):
        """Test successful chat completion."""
        httpx_mock.add_response(
            method="POST",
            url="http://localhost:8080/v1/chat/completions",
            json=mock_response_data,
        )

        with AirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-test-key",
        ) as client:
            response = client.chat(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello!"}],
            )

        assert isinstance(response, ChatResponse)
        assert response.id == "chatcmpl-123"
        assert len(response.choices) == 1
        assert response.choices[0].message.content == "Hello! How can I help you today?"

    @pytest.mark.httpx_mock(can_send_already_matched_responses=True)
    def test_chat_error(self, httpx_mock):
        """Test chat completion error handling."""
        httpx_mock.add_response(
            method="POST",
            url="http://localhost:8080/v1/chat/completions",
            status_code=401,
            text="Unauthorized",
        )

        with AirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-invalid-key",
        ) as client:
            with pytest.raises(AirlockError) as exc_info:
                client.chat(
                    model="gpt-4",
                    messages=[{"role": "user", "content": "Hello!"}],
                )

        assert exc_info.value.status_code == 401


class TestAsyncAirlockClient:
    """Tests for asynchronous client."""

    @pytest.mark.asyncio
    async def test_async_client_builds_correct_headers(self):
        """Test that async client builds correct authorization headers."""
        client = AsyncAirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-test-key",
        )

        headers = client._build_headers('{"test": "body"}')

        assert headers["Authorization"] == "Bearer sk-test-key"
        assert headers["Content-Type"] == "application/json"
        await client.close()

    @pytest.mark.asyncio
    async def test_async_client_context_manager(self):
        """Test that async client works as context manager."""
        async with AsyncAirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-test-key",
        ) as client:
            assert client is not None

    @pytest.mark.asyncio
    @pytest.mark.httpx_mock(can_send_already_matched_responses=True)
    async def test_async_chat_success(self, httpx_mock, mock_response_data):
        """Test successful async chat completion."""
        httpx_mock.add_response(
            method="POST",
            url="http://localhost:8080/v1/chat/completions",
            json=mock_response_data,
        )

        async with AsyncAirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-test-key",
        ) as client:
            response = await client.chat(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello!"}],
            )

        assert isinstance(response, ChatResponse)
        assert response.id == "chatcmpl-123"


class TestTypes:
    """Tests for type definitions."""

    def test_chat_response_parsing(self, mock_response_data):
        """Test that ChatResponse parses correctly."""
        response = ChatResponse.model_validate(mock_response_data)

        assert response.id == "chatcmpl-123"
        assert response.model == "gpt-4"
        assert len(response.choices) == 1
        assert response.choices[0].message.role == "assistant"
        assert response.usage is not None
        assert response.usage.total_tokens == 21

    def test_stream_chunk_parsing(self):
        """Test that StreamChunk parses correctly."""
        chunk_data = {
            "id": "chatcmpl-123",
            "object": "chat.completion.chunk",
            "created": 1677652288,
            "model": "gpt-4",
            "choices": [
                {
                    "index": 0,
                    "delta": {"content": "Hello"},
                    "finish_reason": None,
                }
            ],
        }

        chunk = StreamChunk.model_validate(chunk_data)

        assert chunk.id == "chatcmpl-123"
        assert chunk.choices[0].delta.content == "Hello"
