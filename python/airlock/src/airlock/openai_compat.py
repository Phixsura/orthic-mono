"""
OpenAI-compatible client wrapper.

This module provides a drop-in replacement for the OpenAI client that routes
requests through Airlock Gateway.
"""

from typing import Optional

try:
    from openai import OpenAI, AsyncOpenAI
    from openai._base_client import SyncAPIClient, AsyncAPIClient

    HAS_OPENAI = True
except ImportError:
    HAS_OPENAI = False
    OpenAI = None
    AsyncOpenAI = None

from airlock.auth import RequestSigner


def create_openai_client(
    base_url: str,
    api_key: str,
    *,
    signing_secret: Optional[str] = None,
    timeout: float = 60.0,
    **kwargs,
) -> "OpenAI":
    """
    Create an OpenAI client configured to use Airlock Gateway.

    This is a drop-in replacement for the OpenAI client that routes all
    requests through your Airlock Gateway instance.

    Args:
        base_url: The base URL of the Airlock Gateway.
        api_key: The API key for authentication.
        signing_secret: Optional secret for enterprise request signing.
        timeout: Request timeout in seconds.
        **kwargs: Additional arguments passed to the OpenAI client.

    Returns:
        An OpenAI client configured for Airlock Gateway.

    Raises:
        ImportError: If the openai package is not installed.

    Example:
        ```python
        from airlock.openai_compat import create_openai_client

        client = create_openai_client(
            base_url="http://localhost:8080",
            api_key="sk-your-api-key",
        )

        response = client.chat.completions.create(
            model="gpt-4",
            messages=[{"role": "user", "content": "Hello!"}],
        )
        print(response.choices[0].message.content)
        ```
    """
    if not HAS_OPENAI:
        raise ImportError(
            "The openai package is required for OpenAI compatibility. "
            "Install it with: pip install openai"
        )

    # Ensure base_url ends with /v1 for OpenAI client compatibility
    base_url = base_url.rstrip("/")
    if not base_url.endswith("/v1"):
        base_url = f"{base_url}/v1"

    default_headers = kwargs.pop("default_headers", {})

    # If signing secret is provided, we need to sign each request
    # For now, we'll add a custom header indicating signing is expected
    # The actual signing would need to be done via a custom transport
    if signing_secret:
        # Note: Full request signing with OpenAI client requires custom transport
        # This is a simplified version that adds a marker header
        default_headers["X-Airlock-Signing-Enabled"] = "true"

    return OpenAI(
        base_url=base_url,
        api_key=api_key,
        timeout=timeout,
        default_headers=default_headers,
        **kwargs,
    )


def create_async_openai_client(
    base_url: str,
    api_key: str,
    *,
    signing_secret: Optional[str] = None,
    timeout: float = 60.0,
    **kwargs,
) -> "AsyncOpenAI":
    """
    Create an async OpenAI client configured to use Airlock Gateway.

    This is a drop-in replacement for the AsyncOpenAI client that routes all
    requests through your Airlock Gateway instance.

    Args:
        base_url: The base URL of the Airlock Gateway.
        api_key: The API key for authentication.
        signing_secret: Optional secret for enterprise request signing.
        timeout: Request timeout in seconds.
        **kwargs: Additional arguments passed to the AsyncOpenAI client.

    Returns:
        An AsyncOpenAI client configured for Airlock Gateway.

    Raises:
        ImportError: If the openai package is not installed.

    Example:
        ```python
        from airlock.openai_compat import create_async_openai_client

        client = create_async_openai_client(
            base_url="http://localhost:8080",
            api_key="sk-your-api-key",
        )

        response = await client.chat.completions.create(
            model="gpt-4",
            messages=[{"role": "user", "content": "Hello!"}],
        )
        print(response.choices[0].message.content)
        ```
    """
    if not HAS_OPENAI:
        raise ImportError(
            "The openai package is required for OpenAI compatibility. "
            "Install it with: pip install openai"
        )

    # Ensure base_url ends with /v1 for OpenAI client compatibility
    base_url = base_url.rstrip("/")
    if not base_url.endswith("/v1"):
        base_url = f"{base_url}/v1"

    default_headers = kwargs.pop("default_headers", {})

    if signing_secret:
        default_headers["X-Airlock-Signing-Enabled"] = "true"

    return AsyncOpenAI(
        base_url=base_url,
        api_key=api_key,
        timeout=timeout,
        default_headers=default_headers,
        **kwargs,
    )
