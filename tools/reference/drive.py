#!/usr/bin/env python3
"""Plays the original on a display that original.sh or pod.sh started.

    drive.py <display> <step>...

A step is click:x,y double:x,y right:x,y press:x,y rpress:x,y move:x,y release: rrelease: key:F5
key:ctrl+f key:Return type:words wait:ms or shot:file.png. A mouse step takes the keys held with it
first, as in shift+click:x,y. The example `screen` of stars-client takes the same ones, so that both can
be compared after the same steps.
"""

import os
import subprocess
import sys
import time


def main() -> None:
    display, *steps = sys.argv[1:]
    env = dict(os.environ, DISPLAY=f":{display}")

    def tool(*arguments: str) -> None:
        subprocess.run(["xdotool", *arguments], env=env, check=True)

    def mouse(button: str, *what: str) -> None:
        for one in what:
            tool(one, button)
            time.sleep(0.08)

    for step in steps:
        what, _, how = step.partition(":")
        if what == "wait":
            time.sleep(int(how) / 1000)
        elif what == "shot":
            subprocess.run(["import", "-window", "root", how], env=env, check=True)
        elif what == "key":
            tool("key", "--clearmodifiers", how)
            time.sleep(0.4)
        elif what == "type":
            tool("type", "--delay", "60", how)
            time.sleep(0.3)
        elif what in ("release", "rrelease"):
            mouse("1" if what == "release" else "3", "mouseup")
            time.sleep(0.3)
        else:
            held, _, what = what.rpartition("+")
            keys = held.split("+") if held else []
            for key in keys:
                tool("keydown", key)
            tool("mousemove", *how.split(","))
            time.sleep(0.12)
            button = "3" if what.startswith("r") else "1"
            if what in ("press", "rpress"):
                mouse(button, "mousedown")
            elif what != "move":
                for _ in range(2 if what == "double" else 1):
                    mouse(button, "mousedown", "mouseup")
            time.sleep(0.35)
            for key in keys:
                tool("keyup", key)


if __name__ == "__main__":
    main()
