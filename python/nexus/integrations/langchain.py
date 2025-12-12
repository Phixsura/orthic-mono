"""LangChain integration."""

from typing import Any, Optional

try:
    from langchain.tools import BaseTool
except ImportError:
    BaseTool = object  # type: ignore


class NexusTool(BaseTool):
    """LangChain tool that calls a Nexus workflow."""

    name: str = "nexus_workflow"
    description: str = "Run a Nexus workflow"
    workflow_id: str
    nexus_url: str = "http://localhost:8081"

    def _run(self, input_text: str) -> str:
        """Run the workflow."""
        from ..client import NexusClient

        with NexusClient(self.nexus_url) as client:
            result = client.run_workflow(self.workflow_id, {"input": input_text})
            return str(result.get("output", ""))

    async def _arun(self, input_text: str) -> str:
        """Async run - not implemented."""
        return self._run(input_text)
