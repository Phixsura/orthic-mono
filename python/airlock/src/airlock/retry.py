"""
Retry and fallback utilities for Airlock Gateway.

Provides exponential backoff retry and model fallback capabilities.
"""

from __future__ import annotations

import asyncio
import random
import time
from dataclasses import dataclass, field
from typing import Callable, Optional, TypeVar, List, Union

T = TypeVar("T")


@dataclass
class RetryConfig:
    """Configuration for retry behavior."""

    max_retries: int = 3
    """Maximum number of retry attempts."""

    base_delay: float = 1.0
    """Base delay in seconds between retries."""

    max_delay: float = 60.0
    """Maximum delay in seconds between retries."""

    exponential_base: float = 2.0
    """Base for exponential backoff calculation."""

    jitter: bool = True
    """Whether to add random jitter to delays."""

    retryable_status_codes: List[int] = field(
        default_factory=lambda: [429, 500, 502, 503, 504]
    )
    """HTTP status codes that should trigger a retry."""

    retryable_exceptions: List[type] = field(default_factory=list)
    """Exception types that should trigger a retry."""


@dataclass
class FallbackConfig:
    """Configuration for model fallback behavior."""

    fallback_models: List[str] = field(default_factory=list)
    """List of fallback models to try in order."""

    retry_on_fallback: bool = True
    """Whether to apply retry logic to fallback models too."""


def calculate_delay(
    attempt: int,
    config: RetryConfig,
) -> float:
    """
    Calculate the delay before the next retry attempt.

    Uses exponential backoff with optional jitter.

    Args:
        attempt: The current attempt number (0-indexed).
        config: Retry configuration.

    Returns:
        Delay in seconds.
    """
    delay = min(
        config.base_delay * (config.exponential_base ** attempt),
        config.max_delay,
    )

    if config.jitter:
        # Add random jitter between 0 and delay
        delay = delay * (0.5 + random.random())

    return delay


def should_retry(
    status_code: Optional[int],
    exception: Optional[Exception],
    config: RetryConfig,
) -> bool:
    """
    Determine if a request should be retried.

    Args:
        status_code: HTTP status code from the response, if any.
        exception: Exception raised during the request, if any.
        config: Retry configuration.

    Returns:
        True if the request should be retried.
    """
    if status_code is not None and status_code in config.retryable_status_codes:
        return True

    if exception is not None:
        for exc_type in config.retryable_exceptions:
            if isinstance(exception, exc_type):
                return True

    return False


class RetryHandler:
    """
    Handles retry logic for synchronous operations.

    Example:
        ```python
        retry = RetryHandler(RetryConfig(max_retries=3))

        def make_request():
            response = client.post(url, data=data)
            if response.status_code >= 400:
                raise RequestError(response.status_code)
            return response

        result = retry.execute(make_request)
        ```
    """

    def __init__(self, config: Optional[RetryConfig] = None):
        """
        Initialize the retry handler.

        Args:
            config: Retry configuration. Uses defaults if not provided.
        """
        self.config = config or RetryConfig()

    def execute(
        self,
        func: Callable[[], T],
        on_retry: Optional[Callable[[int, Exception], None]] = None,
    ) -> T:
        """
        Execute a function with retry logic.

        Args:
            func: The function to execute.
            on_retry: Optional callback called before each retry.
                      Receives attempt number and the exception.

        Returns:
            The result of the function.

        Raises:
            The last exception if all retries are exhausted.
        """
        last_exception: Optional[Exception] = None

        for attempt in range(self.config.max_retries + 1):
            try:
                return func()
            except Exception as e:
                last_exception = e

                # Check if we should retry
                status_code = getattr(e, "status_code", None)
                if not should_retry(status_code, e, self.config):
                    raise

                # Check if we have retries left
                if attempt >= self.config.max_retries:
                    raise

                # Calculate delay and wait
                delay = calculate_delay(attempt, self.config)

                if on_retry:
                    on_retry(attempt + 1, e)

                time.sleep(delay)

        # This should never be reached, but just in case
        if last_exception:
            raise last_exception
        raise RuntimeError("Retry loop exited unexpectedly")


class AsyncRetryHandler:
    """
    Handles retry logic for asynchronous operations.

    Example:
        ```python
        retry = AsyncRetryHandler(RetryConfig(max_retries=3))

        async def make_request():
            response = await client.post(url, data=data)
            if response.status_code >= 400:
                raise RequestError(response.status_code)
            return response

        result = await retry.execute(make_request)
        ```
    """

    def __init__(self, config: Optional[RetryConfig] = None):
        """
        Initialize the async retry handler.

        Args:
            config: Retry configuration. Uses defaults if not provided.
        """
        self.config = config or RetryConfig()

    async def execute(
        self,
        func: Callable[[], T],
        on_retry: Optional[Callable[[int, Exception], None]] = None,
    ) -> T:
        """
        Execute an async function with retry logic.

        Args:
            func: The async function to execute.
            on_retry: Optional callback called before each retry.
                      Receives attempt number and the exception.

        Returns:
            The result of the function.

        Raises:
            The last exception if all retries are exhausted.
        """
        last_exception: Optional[Exception] = None

        for attempt in range(self.config.max_retries + 1):
            try:
                return await func()
            except Exception as e:
                last_exception = e

                # Check if we should retry
                status_code = getattr(e, "status_code", None)
                if not should_retry(status_code, e, self.config):
                    raise

                # Check if we have retries left
                if attempt >= self.config.max_retries:
                    raise

                # Calculate delay and wait
                delay = calculate_delay(attempt, self.config)

                if on_retry:
                    on_retry(attempt + 1, e)

                await asyncio.sleep(delay)

        # This should never be reached, but just in case
        if last_exception:
            raise last_exception
        raise RuntimeError("Retry loop exited unexpectedly")
