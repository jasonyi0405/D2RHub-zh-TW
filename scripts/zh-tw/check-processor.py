"""Confirm that a processor checkout is the customized one recorded in buildInfo.json."""
import argparse
import json
from pathlib import Path
import subprocess

INFO = Path(__file__).resolve().parents[2] / "src/localization/buildInfo.json"
# Behaviour this edition depends on; the author's processor has none of these.
REQUIRED = {
    "src/generator.rs": (
        "esc-exit-lobby-v5;window_ms=500;pause_timeout=1;hud_cleanup=0",
        "esc-next-game-v5;window_ms=500;pause_timeout=1;hud_cleanup=0",
        "D2RHubEscExitToLobby",
    ),
    "src/generator/navigation_layer.rs": ("navigation_note_", "scenes_kept_blank", "scenes_not_fully_added"),
    "src/generator/hostile.rs": ("hostile-exit-lobby-v2;control=1;esc=5",),
    "src/main.rs": ("esc_action", "keep_source_pause"),
}


def git(repo, *arguments):
    return subprocess.run(["git", "-C", str(repo), *arguments], capture_output=True, text=True, encoding="utf-8")


def check(repo, info):
    problems = [f"{name}: missing {text!r}" for name, texts in REQUIRED.items()
                for text in texts if text not in (repo / name).read_text(encoding="utf-8")]
    if git(repo, "merge-base", "--is-ancestor", info["processorUpstreamCommit"], "HEAD").returncode:
        problems.append(f"does not contain the author's commit {info['processorUpstreamCommit']}")
    if git(repo, "status", "--porcelain").stdout.strip():
        problems.append("has uncommitted changes")
    tree = git(repo, "rev-parse", "HEAD^{tree}").stdout.strip()
    if tree != info["processorCustomTree"]:
        problems.append(f"source tree {tree} differs from the reviewed {info['processorCustomTree']}")
    return problems


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, type=Path)
    processor = parser.parse_args().repo.resolve()
    found = check(processor, json.loads(INFO.read_text(encoding="utf-8")))
    if found:
        raise SystemExit("Processor check failed:\n- " + "\n- ".join(found))
    print(f"Customized processor verified: {processor}")
