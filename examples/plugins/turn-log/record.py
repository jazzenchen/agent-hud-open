#!/usr/bin/env python3
"""Write one short line per turn event, without prompts or replies."""
import json
import sys
from pathlib import Path

event = json.load(sys.stdin)
with Path("turns.log").open("a", encoding="utf-8") as output:
    print(event["time"], event["agent"]["id"], event["type"], event["event_id"], file=output)
