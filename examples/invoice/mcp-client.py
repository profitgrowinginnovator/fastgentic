"""Call the example's signed MCP tool from the prepared project directory."""
import asyncio
from pathlib import Path
import runpy

root = Path(__file__).resolve().parents[2]
client = runpy.run_path(str(root / "scripts/verify-pr08.py"))["text_sdk"]


async def main():
    token = Path(".fastgentic/mcp-token").read_text()
    for _ in range(60):
        try:
            _, writer = await asyncio.open_connection("127.0.0.1", 49408)
            writer.close()
            await writer.wait_closed()
            break
        except ConnectionRefusedError:
            await asyncio.sleep(0.5)
    else:
        raise TimeoutError("Start the invoice.mcp capability in the second terminal")
    result = await asyncio.wait_for(client(49408, token), timeout=60)
    print(result)


if __name__ == "__main__":
    asyncio.run(main())
