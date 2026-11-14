#!/usr/bin/env python3
"""Writes the crafting recipe and creative tab tables of mako-inventory.

Input: the oracle dump of the real 1.8.9 client
(`./gradlew runClient -PoracleDump=FILE`, see tools/oracle-189), stored as
crates/mako-difftest/traces/1.8.9-creative/tables.json.
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DUMP = ROOT / "crates/mako-difftest/traces/1.8.9-creative/tables.json"
OUT = ROOT / "crates/mako-inventory/src"

SPECIAL = {
    "ArmorDyeRecipeType": "ArmorDye",
    "FireworkRecipeType": "Firework",
    "BannerRecipeDispatcher$CopyingRecipeType": "BannerCopy",
    "BannerRecipeDispatcher$PatternRecipeType": "BannerPattern",
    "BookCloningRecipeType": "BookCloning",
    "MapCloningRecipeType": "MapCloning",
    "RepairingRecipeType": "Repair",
}


def input_of(stack):
    if stack is None:
        return "None"
    return f"Some(Input {{ item: {stack['item']}, damage: {stack['damage']} }})"


def output_of(stack):
    return f"Output {{ item: {stack['item']}, count: {stack['count']}, damage: {stack['damage']} }}"


def recipes(dump):
    lines = [
        "use crate::crafting::{Input, Output, Recipe, Special};",
        "",
        "pub const RECIPES: &[Recipe] = &[",
    ]
    for r in dump["recipes"]:
        if r["kind"] == "shaped":
            inputs = ", ".join(input_of(s) for s in r["inputs"])
            lines.append(
                f"    Recipe::Shaped {{ width: {r['width']}, height: {r['height']}, "
                f"inputs: &[{inputs}], output: {output_of(r['output'])} }},"
            )
        elif r["kind"] == "shapeless":
            inputs = ", ".join(
                f"Input {{ item: {s['item']}, damage: {s['damage']} }}" for s in r["inputs"]
            )
            lines.append(
                f"    Recipe::Shapeless {{ inputs: &[{inputs}], output: {output_of(r['output'])} }},"
            )
        else:
            name = r["class"].rsplit(".", 1)[-1]
            lines.append(f"    Recipe::Special(Special::{SPECIAL[name]}),")
    lines.append("];")
    return "\n".join(lines) + "\n"


def entry(stack):
    tag = ""
    if "wire" in stack:
        wire = bytes.fromhex(stack["wire"])
        tag = ", ".join(str(b) for b in wire[5:])
    return f"Entry {{ item: {stack['item']}, damage: {stack['damage']}, tag: &[{tag}] }}"


def creative(dump):
    lines = [
        "use crate::creative::{Entry, Tab};",
        "",
        "pub const TABS: [Tab; 12] = [",
    ]
    for t in dump["creative"]["tabs"]:
        items = t.get("items")
        body = "&[]" if items is None else "&[" + ", ".join(entry(s) for s in items) + "]"
        slots = "&[" + ", ".join(f"({x}, {y})" for x, y in t["slots"]) + "]"
        icon = t["icon"]
        lines += [
            "    Tab {",
            f"        id: \"{t['id']}\",",
            f"        key: \"{t['key']}\",",
            f"        icon: ({icon['item']}, {icon['damage']}),",
            f"        column: {t['column']},",
            f"        top: {str(t['top']).lower()},",
            f"        scrollbar: {str(t['scrollbar']).lower()},",
            f"        tooltip: {str(t['tooltip']).lower()},",
            f"        texture: \"{t['texture']}\",",
            f"        items: {body},",
            f"        slots: {slots},",
            "    },",
        ]
    lines.append("];")
    return "\n".join(lines) + "\n"


def main():
    dump = json.loads(DUMP.read_text())
    if dump.get("version") != "1.8.9":
        sys.exit("dump is not from 1.8.9")
    (OUT / "recipe_table.rs").write_text(recipes(dump))
    (OUT / "creative_table.rs").write_text(creative(dump))


if __name__ == "__main__":
    main()
