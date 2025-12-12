"""CrewAI integration."""

from typing import Any

try:
    from crewai import Tool
except ImportError:
    Tool = object  # type: ignore


def create_nexus_tool(workflow_id: str, nexus_url: str = "http://localhost:8081") -> Any:
    """Create a CrewAI tool that calls a Nexus workflow."""
    from ..client import NexusClient

    def run_workflow(input_text: str) -> str:
        with NexusClient(nexus_url) as client:
            result = client.run_workflow(workflow_id, {"input": input_text})
            return str(result.get("output", ""))

    return Tool(
        name=f"nexus_{workflow_id}",
        description=f"Run Nexus workflow {workflow_id}",
        func=run_workflow,
    )
