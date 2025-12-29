"""Tests for retry utilities."""

import time
import pytest

from airlock.retry import (
    RetryConfig,
    RetryHandler,
    calculate_delay,
    should_retry,
)


class TestRetryConfig:
    """Tests for RetryConfig."""

    def test_default_config(self):
        """Test default configuration values."""
        config = RetryConfig()

        assert config.max_retries == 3
        assert config.base_delay == 1.0
        assert config.max_delay == 60.0
        assert config.exponential_base == 2.0
        assert config.jitter is True
        assert 429 in config.retryable_status_codes
        assert 500 in config.retryable_status_codes

    def test_custom_config(self):
        """Test custom configuration."""
        config = RetryConfig(
            max_retries=5,
            base_delay=0.5,
            max_delay=30.0,
            jitter=False,
        )

        assert config.max_retries == 5
        assert config.base_delay == 0.5
        assert config.max_delay == 30.0
        assert config.jitter is False


class TestCalculateDelay:
    """Tests for calculate_delay function."""

    def test_exponential_backoff(self):
        """Test that delay increases exponentially."""
        config = RetryConfig(base_delay=1.0, exponential_base=2.0, jitter=False)

        assert calculate_delay(0, config) == 1.0
        assert calculate_delay(1, config) == 2.0
        assert calculate_delay(2, config) == 4.0
        assert calculate_delay(3, config) == 8.0

    def test_max_delay_cap(self):
        """Test that delay is capped at max_delay."""
        config = RetryConfig(base_delay=1.0, max_delay=5.0, jitter=False)

        assert calculate_delay(10, config) == 5.0

    def test_jitter_adds_randomness(self):
        """Test that jitter adds randomness to delay."""
        config = RetryConfig(base_delay=1.0, jitter=True)

        delays = [calculate_delay(1, config) for _ in range(10)]

        # With jitter, not all delays should be the same
        assert len(set(delays)) > 1


class TestShouldRetry:
    """Tests for should_retry function."""

    def test_retryable_status_codes(self):
        """Test that retryable status codes trigger retry."""
        config = RetryConfig()

        assert should_retry(429, None, config) is True
        assert should_retry(500, None, config) is True
        assert should_retry(502, None, config) is True
        assert should_retry(503, None, config) is True
        assert should_retry(504, None, config) is True

    def test_non_retryable_status_codes(self):
        """Test that non-retryable status codes don't trigger retry."""
        config = RetryConfig()

        assert should_retry(400, None, config) is False
        assert should_retry(401, None, config) is False
        assert should_retry(403, None, config) is False
        assert should_retry(404, None, config) is False

    def test_retryable_exceptions(self):
        """Test that retryable exceptions trigger retry."""
        config = RetryConfig(retryable_exceptions=[ConnectionError, TimeoutError])

        assert should_retry(None, ConnectionError(), config) is True
        assert should_retry(None, TimeoutError(), config) is True
        assert should_retry(None, ValueError(), config) is False


class TestRetryHandler:
    """Tests for RetryHandler."""

    def test_success_on_first_try(self):
        """Test that successful function returns immediately."""
        handler = RetryHandler(RetryConfig(max_retries=3))
        call_count = 0

        def func():
            nonlocal call_count
            call_count += 1
            return "success"

        result = handler.execute(func)

        assert result == "success"
        assert call_count == 1

    def test_retry_on_retryable_error(self):
        """Test that retryable errors trigger retry."""
        config = RetryConfig(
            max_retries=2,
            base_delay=0.01,  # Short delay for testing
            jitter=False,
        )
        handler = RetryHandler(config)
        call_count = 0

        class RetryableError(Exception):
            status_code = 500

        def func():
            nonlocal call_count
            call_count += 1
            if call_count < 3:
                raise RetryableError("Server error")
            return "success"

        result = handler.execute(func)

        assert result == "success"
        assert call_count == 3

    def test_max_retries_exceeded(self):
        """Test that exception is raised after max retries."""
        config = RetryConfig(
            max_retries=2,
            base_delay=0.01,
            jitter=False,
        )
        handler = RetryHandler(config)
        call_count = 0

        class RetryableError(Exception):
            status_code = 500

        def func():
            nonlocal call_count
            call_count += 1
            raise RetryableError("Always fails")

        with pytest.raises(RetryableError):
            handler.execute(func)

        assert call_count == 3  # 1 initial + 2 retries

    def test_non_retryable_error_not_retried(self):
        """Test that non-retryable errors are not retried."""
        handler = RetryHandler(RetryConfig(max_retries=3))
        call_count = 0

        class NonRetryableError(Exception):
            status_code = 400

        def func():
            nonlocal call_count
            call_count += 1
            raise NonRetryableError("Bad request")

        with pytest.raises(NonRetryableError):
            handler.execute(func)

        assert call_count == 1  # No retries

    def test_on_retry_callback(self):
        """Test that on_retry callback is called."""
        config = RetryConfig(
            max_retries=2,
            base_delay=0.01,
            jitter=False,
        )
        handler = RetryHandler(config)
        retry_attempts = []

        class RetryableError(Exception):
            status_code = 500

        def func():
            if len(retry_attempts) < 2:
                raise RetryableError("Error")
            return "success"

        def on_retry(attempt, exc):
            retry_attempts.append(attempt)

        result = handler.execute(func, on_retry=on_retry)

        assert result == "success"
        assert retry_attempts == [1, 2]
