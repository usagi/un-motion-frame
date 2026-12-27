"""Local verification only. Never publishes or changes package metadata."""
import os
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
target = Path(os.environ.get("CARGO_TARGET_DIR",root/"target/review")).resolve()
subprocess.run(["cargo","package","--workspace","--target-dir",str(target),"-j","3",*sys.argv[1:]],cwd=root,check=True)
