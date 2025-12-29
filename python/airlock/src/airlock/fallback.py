"""
Fallback client for Airlock Gateway.

Provides automatic model fallback when primary model fails.
"""

from __future__ import annotations

from typing import Iterator, AsyncIterator, Optional, List, Union, Dict, Callable
import logging

from airlock.client import AirlockClient, AsyncAirlockClient, AirlockError
from airlock.types import Message, ChatResponse, StreamChunk
from airlock.retry import RetryConfig, RetryHandler, AsyncRetryHandler

logger = logging.getLogger(__name__)


class FallbackClient:
    """
    Synchronous client with automatic model fallback and retry.

    When a request fails, automatically tries fallback models in order.

    Example:
        ```python
        client = FallbackClient(
            base_url="http://localhost:8080",
            api_key="sk-your-api-key",
            fallback_models=["gpt-4", "gpt-3.5-turbo", "claude-3-sonnet"],
        )

        # Will try gpt-4 first, then gpt-3.5-turbo, then claude-3-sonnet
        response = client.chat(
            model="gpt-4",
            messages=[{"role": "user", "content": "Hello!"}],
        )
        ```
    """

    def __init__(
        self,
        base_url: str,
        api_key: str,
        *,
        fallback_models: Optional[List[str]] = None,
        retry_config: Optional[RetryConfig] = None,
        signing_secret: Optional[str] = None,
        timeout: float = 60.0,
        on_fallback: Optional[Callable[[str, str, Exception], None]] = None,
    ):
        """
        Initialize the fallback client.

        Args:
            base_url: The base URL of the Airlock Gateway.
            api_key: The API key for authentication.
            fallback_models: List of fallback models to try in order.
            retry_config: Configuration for retry behavior.
            signing_secret: Optional secret for enterprise request signing.
            timeout: Request timeout in seconds.
            on_fallback: Optional callback when falling back to another model.
                        Receives (failed_model, next_model, exception).
        """
        self._client = AirlockClient(
            base_url=base_url,
            api_key=api_key,
            signing_secret=signing_secret,
            timeout=timeout,
        )
        self._fallback_models = fallback_models or []
        self._retry_config = retry_config or RetryConfig()
        self._retry_handler = RetryHandler(self._retry_config)
        self._on_fallback = on_fallback

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc_val, exc_tb):
        self.close()

    def close(self):
        """Close the underlying HTTP client."""
        self._client.close()

    def chat(
        self,
        model: str,
        messages: List[Union[dict, Message]],
        *,
        temperature: Optional[float] = None,
        max_tokens: Optional[int] = None,
        top_p: Optional[float] = None,
        stop: Optional[List[str]] = None,
        presence_penalty: Optional[float] = None,
        frequency_penalty: Optional[float] = None,
        user: Optional[str] = None,
    ) -> ChatResponse:
        """
        Send a chat completion request with fallback support.

        Args:
            model: The primary model to use.
            messages: List of messages in the conversation.
            temperature: Sampling temperature (0-2).
            max_tokens: Maximum tokens to generate.
            top_p: Nucleus sampling parameter.
            stop: Stop sequences.
            presence_penalty: Presence penalty (-2 to 2).
            frequency_penalty: Frequency penalty (-2 to 2).
            user: Optional user identifier.

        Returns:
            ChatResponse containing the model's response.

        Raises:
            AirlockError: If all models fail.
        """
        models_to_try = [model] + [m for m in self._fallback_models if m != model]
        last_exception: Optional[Exception] = None

        for i, current_model in enumerate(models_to_try):
            try:

                def make_request():
                    return self._client.chat(
                        model=current_model,
                        messages=messages,
                        temperature=temperature,
                        max_tokens=max_tokens,
                        top_p=top_p,
                        stop=stop,
                        presence_penalty=presence_penalty,
                        frequency_penalty=frequency_penalty,
                        user=user,
                    )

                return self._retry_handler.execute(make_request)

            except Exception as e:
                last_exception = e
                logger.warning(
                    f"Model {current_model} failed: {e}",
                    extra={"model": current_model, "attempt": i + 1},
                )

                # Check if there's a next model to try
                if i + 1 < len(models_to_try):
                    next_model = models_to_try[i + 1]
                    if self._on_fallback:
                        self._on_fallback(current_model, next_model, e)
                    logger.info(
                        f"Falling back from {current_model} to {next_model}",
                        extra={"from_model": current_model, "to_model": next_model},
                    )

        # All models failed
        if last_exception:
            raise last_exception
        raise AirlockError("All models failed")

    def chat_stream(
        self,
        model: str,
        messages: List[Union[dict, Message]],
        *,
        temperature: Optional[float] = None,
        max_tokens: Optional[int] = None,
        top_p: Optional[float] = None,
        stop: Optional[List[str]] = None,
        presence_penalty: Optional[float] = None,
        frequency_penalty: Optional[float] = None,
        user: Optional[str] = None,
    ) -> Iterator[StreamChunk]:
        """
        Send a streaming chat completion request with fallback support.

        Note: Fallback only happens before streaming starts. Once streaming
        begins, any errors will be raised directly.

        Args:
            model: The primary model to use.
            messages: List of messages in the conversation.
            temperature: Sampling temperature (0-2).
            max_tokens: Maximum tokens to generate.
            top_p: Nucleus sampling parameter.
            stop: Stop sequences.
            presence_penalty: Presence penalty (-2 to 2).
            frequency_penalty: Frequency penalty (-2 to 2).
            user: Optional user identifier.

        Yields:
            StreamChunk objects containing incremental response data.

        Raises:
            AirlockError: If all models fail to start streaming.
        """
        models_to_try = [model] + [m for m in self._fallback_models if m != model]
        last_exception: Optional[Exception] = None

        for i, current_model in enumerate(models_to_try):
            try:
                # For streaming, we yield from the first successful attempt
                yield from self._client.chat_stream(
                    model=current_model,
                    messages=messages,
                    temperature=temperature,
                    max_tokens=max_tokens,
                    top_p=top_p,
                    stop=stop,
                    presence_penalty=presence_penalty,
                    frequency_penalty=frequency_penalty,
                    user=user,
                )
                return  # Successfully completed streaming

            except Exception as e:
                last_exception = e
                logger.warning(
                    f"Model {current_model} streaming failed: {e}",
                    extra={"model": current_model, "attempt": i + 1},
                )

                if i + 1 < len(models_to_try):
                    next_model = models_to_try[i + 1]
                    if self._on_fallback:
                        self._on_fallback(current_model, next_model, e)
                    logger.info(
                        f"Falling back from {current_model} to {next_model}",
                        extra={"from_model": current_model, "to_model": next_model},
                    )

        if last_exception:
            raise last_exception
        raise AirlockError("All models failed")


class AsyncFallbackClient:
    """
    Asynchronous client with automatic model fallback and retry.

    When a request fails, automatically tries fallback models in order.

    Example:
        ```python
        async with AsyncFallbackClient(
            base_url="http://localhost:8080",
            api_key="sk-your-api-key",
            fallback_models=["gpt-4", "gpt-3.5-turbo", "claude-3-sonnet"],
        ) as client:
            response = await client.chat(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello!"}],
            )
        ```
    """

    def __init__(
        self,
        base_url: str,
        api_key: str,
        *,
        fallback_models: Optional[List[str]] = None,
        retry_config: Optional[RetryConfig] = None,
        signing_secret: Optional[str] = None,
        timeout: float = 60.0,
        on_fallback: Optional[Callable[[str, str, Exception], None]] = None,
    ):
        """
        Initialize the async fallback client.

        Args:
            base_url: The base URL of the Airlock Gateway.
            api_key: The API key for authentication.
            fallback_models: List of fallback models to try in order.
            retry_config: Configuration for retry behavior.
            signing_secret: Optional secret for enterprise request signing.
            timeout: Request timeout in seconds.
            on_fallback: Optional callback when falling back to another model.
                        Receives (failed_model, next_model, exception).
        """
        self._client = AsyncAirlockClient(
            base_url=base_url,
            api_key=api_key,
            signing_secret=signing_secret,
            timeout=timeout,
        )
        self._fallback_models = fallback_models or []
        self._retry_config = retry_config or RetryConfig()
        self._retry_handler = AsyncRetryHandler(self._retry_config)
        self._on_fallback = on_fallback

    async def __aenter__(self):
        return self

    async def __aexit__(self, exc_type, exc_val, exc_tb):
        await self.close()

    async def close(self):
        """Close the underlying HTTP client."""
        await self._client.close()

    async def chat(
        self,
        model: str,
        messages: List[Union[dict, Message]],
        *,
        temperature: Optional[float] = None,
        max_tokens: Optional[int] = None,
        top_p: Optional[float] = None,
        stop: Optional[List[str]] = None,
        presence_penalty: Optional[float] = None,
        frequency_penalty: Optional[float] = None,
        user: Optional[str] = None,
    ) -> ChatResponse:
        """
        Send a chat completion request with fallback support.

        Args:
            model: The primary model to use.
            messages: List of messages in the conversation.
            temperature: Sampling temperature (0-2).
            max_tokens: Maximum tokens to generate.
            top_p: Nucleus sampling parameter.
            stop: Stop sequences.
            presence_penalty: Presence penalty (-2 to 2).
            frequency_penalty: Frequency penalty (-2 to 2).
            user: Optional user identifier.

        Returns:
            ChatResponse containing the model's response.

        Raises:
            AirlockError: If all models fail.
        """
        models_to_try = [model] + [m for m in self._fallback_models if m != model]
        last_exception: Optional[Exception] = None

        for i, current_model in enumerate(models_to_try):
            try:

                async def make_request():
                    return await self._client.chat(
                        model=current_model,
                        messages=messages,
                        temperature=temperature,
                        max_tokens=max_tokens,
                        top_p=top_p,
                        stop=stop,
                        presence_penalty=presence_penalty,
                        frequency_penalty=frequency_penalty,
                        user=user,
                    )

                return await self._retry_handler.execute(make_request)

            except Exception as e:
                last_exception = e
                logger.warning(
                    f"Model {current_model} failed: {e}",
                    extra={"model": current_model, "attempt": i + 1},
                )

                if i + 1 < len(models_to_try):
                    next_model = models_to_try[i + 1]
                    if self._on_fallback:
                        self._on_fallback(current_model, next_model, e)
                    logger.info(
                        f"Falling back from {current_model} to {next_model}",
                        extra={"from_model": current_model, "to_model": next_model},
                    )

        if last_exception:
            raise last_exception
        raise AirlockError("All models failed")

    async def chat_stream(
        self,
        model: str,
        messages: List[Union[dict, Message]],
        *,
        temperature: Optional[float] = None,
        max_tokens: Optional[int] = None,
        top_p: Optional[float] = None,
        stop: Optional[List[str]] = None,
        presence_penalty: Optional[float] = None,
        frequency_penalty: Optional[float] = None,
        user: Optional[str] = None,
    ) -> AsyncIterator[StreamChunk]:
        """
        Send a streaming chat completion request with fallback support.

        Args:
            model: The primary model to use.
            messages: List of messages in the conversation.
            temperature: Sampling temperature (0-2).
            max_tokens: Maximum tokens to generate.
            top_p: Nucleus sampling parameter.
            stop: Stop sequences.
            presence_penalty: Presence penalty (-2 to 2).
            frequency_penalty: Frequency penalty (-2 to 2).
            user: Optional user identifier.

        Yields:
            StreamChunk objects containing incremental response data.

        Raises:
            AirlockError: If all models fail to start streaming.
        """
        models_to_try = [model] + [m for m in self._fallback_models if m != model]
        last_exception: Optional[Exception] = None

        for i, current_model in enumerate(models_to_try):
            try:
                async for chunk in self._client.chat_stream(
                    model=current_model,
                    messages=messages,
                    temperature=temperature,
                    max_tokens=max_tokens,
                    top_p=top_p,
                    stop=stop,
                    presence_penalty=presence_penalty,
                    frequency_penalty=frequency_penalty,
                    user=user,
                ):
                    yield chunk
                return  # Successfully completed streaming

            except Exception as e:
                last_exception = e
                logger.warning(
                    f"Model {current_model} streaming failed: {e}",
                    extra={"model": current_model, "attempt": i + 1},
                )

                if i + 1 < len(models_to_try):
                    next_model = models_to_try[i + 1]
                    if self._on_fallback:
                        self._on_fallback(current_model, next_model, e)
                    logger.info(
                        f"Falling back from {current_model} to {next_model}",
                        extra={"from_model": current_model, "to_model": next_model},
                    )

        if last_exception:
            raise last_exception
        raise AirlockError("All models failed")
