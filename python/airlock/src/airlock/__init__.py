"""
Airlock Gateway Python SDK

OpenAI-compatible LLM API Gateway client with streaming, retry, fallback,
and enterprise auth support.
"""

from __future__ import annotations

from airlock.client import AirlockClient, AsyncAirlockClient, AirlockError
from airlock.types import (
    Message,
    ChatRequest,
    ChatResponse,
    ChatChoice,
    Usage,
    StreamDelta,
    StreamChoice,
    StreamChunk,
)
from airlock.auth import RequestSigner
from airlock.openai_compat import create_openai_client, create_async_openai_client
from airlock.retry import RetryConfig, RetryHandler, AsyncRetryHandler
from airlock.fallback import FallbackClient, AsyncFallbackClient

__version__ = "0.1.0"

__all__ = [
    # Core clients
    "AirlockClient",
    "AsyncAirlockClient",
    "AirlockError",
    # Fallback clients
    "FallbackClient",
    "AsyncFallbackClient",
    # Chat types
    "Message",
    "ChatRequest",
    "ChatResponse",
    "ChatChoice",
    "Usage",
    "StreamDelta",
    "StreamChoice",
    "StreamChunk",
    # Auth
    "RequestSigner",
    # Retry
    "RetryConfig",
    "RetryHandler",
    "AsyncRetryHandler",
    # OpenAI compatibility
    "create_openai_client",
    "create_async_openai_client",
]
