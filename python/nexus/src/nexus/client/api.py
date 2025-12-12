"""Nexus API client implementation."""

import httpx
from typing import Any, Optional


class NexusClient:
    """Client for Nexus API."""

    def __init__(self, base_url: str = "http://localhost:8081", api_key: Optional[str] = None):
        self.base_url = base_url
        self.api_key = api_key
        self._client = httpx.Client(
            base_url=base_url,
            headers={"Authorization": f"Bearer {api_key}"} if api_key else {},
        )

    def list_workflows(self) -> list[dict[str, Any]]:
        """List all workflows."""
        resp = self._client.get("/api/workflows")
        resp.raise_for_status()
        return resp.json()["workflows"]

    def run_workflow(self, workflow_id: str, inputs: dict[str, Any]) -> dict[str, Any]:
        """Run a workflow."""
        resp = self._client.post(
            f"/api/workflows/{workflow_id}/run",
            json={"inputs": inputs},
        )
        resp.raise_for_status()
        return resp.json()

    def close(self):
        """Close the client."""
        self._client.close()

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()
