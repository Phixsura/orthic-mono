"""
Airlock Gateway Python SDK

OpenAI-compatible LLM API Gateway client with streaming and enterprise auth support.
"""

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

__version__ = "0.1.0"

__all__ = [
    # Core clients
    "AirlockClient",
    "AsyncAirlockClient",
    "AirlockError",
    # Types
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
    # OpenAI compatibility
    "create_openai_client",
    "create_async_openai_client",
]
