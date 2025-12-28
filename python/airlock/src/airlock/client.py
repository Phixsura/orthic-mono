"""
Airlock Gateway client implementations.

Provides both synchronous and asynchronous clients for the Airlock Gateway API.
"""

from __future__ import annotations

from typing import Iterator, AsyncIterator, Optional, List, Union, Dict
import json

import httpx

from airlock.types import (
    Message,
    ChatRequest,
    ChatResponse,
    StreamChunk,
)
from airlock.auth import RequestSigner


class AirlockError(Exception):
    """Base exception for Airlock client errors."""

    def __init__(self, message: str, status_code: Optional[int] = None):
        super().__init__(message)
        self.status_code = status_code


class AirlockClient:
    """
    Synchronous client for Airlock Gateway.

    Example:
        ```python
        client = AirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-your-api-key",
        )

        response = client.chat(
            model="gpt-4",
            messages=[{"role": "user", "content": "Hello!"}],
        )
        print(response.choices[0].message.content)

        # Streaming
        for chunk in client.chat_stream(
            model="gpt-4",
            messages=[{"role": "user", "content": "Hello!"}],
        ):
            print(chunk.choices[0].delta.content, end="")
        ```
    """

    def __init__(
        self,
        base_url: str,
        api_key: str,
        *,
        signing_secret: Optional[str] = None,
        timeout: float = 60.0,
    ):
        """
        Initialize the Airlock client.

        Args:
            base_url: The base URL of the Airlock Gateway.
            api_key: The API key for authentication.
            signing_secret: Optional secret for enterprise request signing.
            timeout: Request timeout in seconds.
        """
        self._base_url = base_url.rstrip("/")
        self._api_key = api_key
        self._signer = RequestSigner(signing_secret) if signing_secret else None
        self._client = httpx.Client(timeout=timeout)

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc_val, exc_tb):
        self.close()

    def close(self):
        """Close the underlying HTTP client."""
        self._client.close()

    def _build_headers(self, body: str) -> Dict[str, str]:
        """Build request headers including auth and optional signing."""
        headers = {
            "Authorization": f"Bearer {self._api_key}",
            "Content-Type": "application/json",
        }
        if self._signer:
            headers.update(self._signer.sign(body).to_dict())
        return headers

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
        Send a chat completion request.

        Args:
            model: The model/endpoint ID to use.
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
            AirlockError: If the request fails.
        """
        # Convert dict messages to Message objects
        msg_list = [
            Message(**m) if isinstance(m, dict) else m for m in messages
        ]

        request = ChatRequest(
            model=model,
            messages=msg_list,
            temperature=temperature,
            max_tokens=max_tokens,
            top_p=top_p,
            stream=False,
            stop=stop,
            presence_penalty=presence_penalty,
            frequency_penalty=frequency_penalty,
            user=user,
        )

        body = request.model_dump_json(exclude_none=True)
        headers = self._build_headers(body)

        response = self._client.post(
            f"{self._base_url}/v1/chat/completions",
            content=body,
            headers=headers,
        )

        if response.status_code != 200:
            raise AirlockError(
                f"Request failed: {response.text}",
                status_code=response.status_code,
            )

        return ChatResponse.model_validate(response.json())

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
        Send a streaming chat completion request.

        Args:
            model: The model/endpoint ID to use.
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
            AirlockError: If the request fails.
        """
        msg_list = [
            Message(**m) if isinstance(m, dict) else m for m in messages
        ]

        request = ChatRequest(
            model=model,
            messages=msg_list,
            temperature=temperature,
            max_tokens=max_tokens,
            top_p=top_p,
            stream=True,
            stop=stop,
            presence_penalty=presence_penalty,
            frequency_penalty=frequency_penalty,
            user=user,
        )

        body = request.model_dump_json(exclude_none=True)
        headers = self._build_headers(body)

        with self._client.stream(
            "POST",
            f"{self._base_url}/v1/chat/completions",
            content=body,
            headers=headers,
        ) as response:
            if response.status_code != 200:
                response.read()
                raise AirlockError(
                    f"Request failed: {response.text}",
                    status_code=response.status_code,
                )

            for line in response.iter_lines():
                if not line:
                    continue

                # SSE format: "data: {...}"
                if line.startswith("data: "):
                    data = line[6:]  # Remove "data: " prefix
                    if data == "[DONE]":
                        break
                    try:
                        chunk_data = json.loads(data)
                        yield StreamChunk.model_validate(chunk_data)
                    except json.JSONDecodeError:
                        continue


class AsyncAirlockClient:
    """
    Asynchronous client for Airlock Gateway.

    Example:
        ```python
        async with AsyncAirlockClient(
            base_url="http://localhost:8080",
            api_key="sk-your-api-key",
        ) as client:
            response = await client.chat(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello!"}],
            )
            print(response.choices[0].message.content)

            # Streaming
            async for chunk in client.chat_stream(
                model="gpt-4",
                messages=[{"role": "user", "content": "Hello!"}],
            ):
                print(chunk.choices[0].delta.content, end="")
        ```
    """

    def __init__(
        self,
        base_url: str,
        api_key: str,
        *,
        signing_secret: Optional[str] = None,
        timeout: float = 60.0,
    ):
        """
        Initialize the async Airlock client.

        Args:
            base_url: The base URL of the Airlock Gateway.
            api_key: The API key for authentication.
            signing_secret: Optional secret for enterprise request signing.
            timeout: Request timeout in seconds.
        """
        self._base_url = base_url.rstrip("/")
        self._api_key = api_key
        self._signer = RequestSigner(signing_secret) if signing_secret else None
        self._client = httpx.AsyncClient(timeout=timeout)

    async def __aenter__(self):
        return self

    async def __aexit__(self, exc_type, exc_val, exc_tb):
        await self.close()

    async def close(self):
        """Close the underlying HTTP client."""
        await self._client.aclose()

    def _build_headers(self, body: str) -> Dict[str, str]:
        """Build request headers including auth and optional signing."""
        headers = {
            "Authorization": f"Bearer {self._api_key}",
            "Content-Type": "application/json",
        }
        if self._signer:
            headers.update(self._signer.sign(body).to_dict())
        return headers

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
        Send a chat completion request.

        Args:
            model: The model/endpoint ID to use.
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
            AirlockError: If the request fails.
        """
        msg_list = [
            Message(**m) if isinstance(m, dict) else m for m in messages
        ]

        request = ChatRequest(
            model=model,
            messages=msg_list,
            temperature=temperature,
            max_tokens=max_tokens,
            top_p=top_p,
            stream=False,
            stop=stop,
            presence_penalty=presence_penalty,
            frequency_penalty=frequency_penalty,
            user=user,
        )

        body = request.model_dump_json(exclude_none=True)
        headers = self._build_headers(body)

        response = await self._client.post(
            f"{self._base_url}/v1/chat/completions",
            content=body,
            headers=headers,
        )

        if response.status_code != 200:
            raise AirlockError(
                f"Request failed: {response.text}",
                status_code=response.status_code,
            )

        return ChatResponse.model_validate(response.json())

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
        Send a streaming chat completion request.

        Args:
            model: The model/endpoint ID to use.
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
            AirlockError: If the request fails.
        """
        msg_list = [
            Message(**m) if isinstance(m, dict) else m for m in messages
        ]

        request = ChatRequest(
            model=model,
            messages=msg_list,
            temperature=temperature,
            max_tokens=max_tokens,
            top_p=top_p,
            stream=True,
            stop=stop,
            presence_penalty=presence_penalty,
            frequency_penalty=frequency_penalty,
            user=user,
        )

        body = request.model_dump_json(exclude_none=True)
        headers = self._build_headers(body)

        async with self._client.stream(
            "POST",
            f"{self._base_url}/v1/chat/completions",
            content=body,
            headers=headers,
        ) as response:
            if response.status_code != 200:
                await response.aread()
                raise AirlockError(
                    f"Request failed: {response.text}",
                    status_code=response.status_code,
                )

            async for line in response.aiter_lines():
                if not line:
                    continue

                # SSE format: "data: {...}"
                if line.startswith("data: "):
                    data = line[6:]  # Remove "data: " prefix
                    if data == "[DONE]":
                        break
                    try:
                        chunk_data = json.loads(data)
                        yield StreamChunk.model_validate(chunk_data)
                    except json.JSONDecodeError:
                        continue
