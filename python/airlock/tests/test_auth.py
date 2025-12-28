"""Tests for authentication utilities."""

import time

from airlock.auth import RequestSigner, verify_signature


def test_request_signer_creates_valid_signature():
    """Test that RequestSigner creates a valid signature."""
    signer = RequestSigner("test-secret-key")
    body = '{"model": "gpt-4", "messages": []}'

    signed = signer.sign(body)

    assert signed.timestamp.isdigit()
    assert len(signed.nonce) == 32  # UUID hex
    assert len(signed.signature) == 64  # SHA256 hex


def test_request_signer_produces_different_nonces():
    """Test that each signing produces a different nonce."""
    signer = RequestSigner("test-secret-key")
    body = '{"test": "data"}'

    signed1 = signer.sign(body)
    signed2 = signer.sign(body)

    assert signed1.nonce != signed2.nonce


def test_signed_headers_to_dict():
    """Test SignedHeaders.to_dict() returns correct headers."""
    signer = RequestSigner("test-secret-key")
    body = '{"test": "data"}'

    signed = signer.sign(body)
    headers = signed.to_dict()

    assert "X-Signature-Timestamp" in headers
    assert "X-Signature-Nonce" in headers
    assert "X-Signature" in headers
    assert headers["X-Signature-Timestamp"] == signed.timestamp
    assert headers["X-Signature-Nonce"] == signed.nonce
    assert headers["X-Signature"] == signed.signature


def test_verify_signature_accepts_valid_signature():
    """Test that verify_signature accepts a valid signature."""
    secret = "test-secret-key"
    signer = RequestSigner(secret)
    body = '{"model": "gpt-4", "messages": []}'

    signed = signer.sign(body)

    assert verify_signature(
        secret_key=secret,
        timestamp=signed.timestamp,
        nonce=signed.nonce,
        signature=signed.signature,
        body=body,
    )


def test_verify_signature_rejects_wrong_secret():
    """Test that verify_signature rejects signatures with wrong secret."""
    signer = RequestSigner("correct-secret")
    body = '{"test": "data"}'

    signed = signer.sign(body)

    assert not verify_signature(
        secret_key="wrong-secret",
        timestamp=signed.timestamp,
        nonce=signed.nonce,
        signature=signed.signature,
        body=body,
    )


def test_verify_signature_rejects_modified_body():
    """Test that verify_signature rejects modified request bodies."""
    secret = "test-secret-key"
    signer = RequestSigner(secret)
    original_body = '{"test": "original"}'
    modified_body = '{"test": "modified"}'

    signed = signer.sign(original_body)

    assert not verify_signature(
        secret_key=secret,
        timestamp=signed.timestamp,
        nonce=signed.nonce,
        signature=signed.signature,
        body=modified_body,
    )


def test_verify_signature_rejects_expired_timestamp():
    """Test that verify_signature rejects expired timestamps."""
    secret = "test-secret-key"
    body = '{"test": "data"}'
    old_timestamp = str(int(time.time()) - 600)  # 10 minutes ago
    nonce = "abc123"

    # Create a signature with old timestamp
    import hashlib
    import hmac

    message = f"{old_timestamp}{nonce}".encode("utf-8") + body.encode("utf-8")
    signature = hmac.new(secret.encode("utf-8"), message, hashlib.sha256).hexdigest()

    # Should reject because timestamp is too old (default max_age is 300s)
    assert not verify_signature(
        secret_key=secret,
        timestamp=old_timestamp,
        nonce=nonce,
        signature=signature,
        body=body,
    )


def test_verify_signature_rejects_invalid_timestamp():
    """Test that verify_signature rejects non-numeric timestamps."""
    secret = "test-secret-key"
    body = '{"test": "data"}'

    assert not verify_signature(
        secret_key=secret,
        timestamp="not-a-number",
        nonce="abc123",
        signature="some-signature",
        body=body,
    )
