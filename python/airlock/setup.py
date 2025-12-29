"""Setup script for backwards compatibility with pip install."""

from setuptools import setup, find_packages

setup(
    name="orthic-airlock",
    version="0.1.0",
    description="Python SDK for Airlock Gateway - OpenAI-compatible LLM API Gateway",
    author="Lyphixia Wang",
    author_email="lyphixia@orthic.dev",
    url="https://github.com/orthic/orthic-mono",
    license="BSL-1.1",
    packages=find_packages(where="src"),
    package_dir={"": "src"},
    python_requires=">=3.9",
    install_requires=[
        "httpx>=0.25",
        "pydantic>=2.0",
    ],
    extras_require={
        "openai": ["openai>=1.0"],
        "dev": [
            "pytest>=7.0",
            "pytest-asyncio>=0.21",
            "pytest-httpx>=0.21",
            "mypy>=1.0",
            "ruff>=0.1",
        ],
    },
    classifiers=[
        "Development Status :: 4 - Beta",
        "Intended Audience :: Developers",
        "Programming Language :: Python :: 3",
        "Programming Language :: Python :: 3.9",
        "Programming Language :: Python :: 3.10",
        "Programming Language :: Python :: 3.11",
        "Programming Language :: Python :: 3.12",
        "Topic :: Software Development :: Libraries :: Python Modules",
    ],
    keywords=["llm", "gateway", "openai", "api", "proxy"],
)
