import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
GRAMMAR = HERE.parent / "syntaxes" / "turtly.tmLanguage.json"
EXAMPLES = ROOT / "examples"


def translate(pattern):
    return pattern.replace("\\p{L}", "A-Za-z").replace("\\p{N}", "0-9")


def compile_rule(rule, where):
    if "include" in rule:
        raise SystemExit(f"unsupported include in grammar rule {where}")
    if "match" in rule:
        try:
            return ("match", re.compile(translate(rule["match"]), re.MULTILINE))
        except re.error as error:
            raise SystemExit(f"bad match pattern in {where}: {error}")
    if "begin" in rule and "end" in rule:
        try:
            begin = re.compile(translate(rule["begin"]), re.MULTILINE)
            end = re.compile(translate(rule["end"]), re.MULTILINE)
        except re.error as error:
            raise SystemExit(f"bad begin/end pattern in {where}: {error}")
        inner = [
            compile_rule(child, f"{where}.patterns[{index}]")
            for index, child in enumerate(rule.get("patterns", []))
        ]
        return ("region", begin, end, inner)
    raise SystemExit(f"unsupported grammar rule {where}")


def load_rules():
    grammar = json.loads(GRAMMAR.read_text(encoding="utf-8"))
    if grammar.get("scopeName") != "source.turtly":
        raise SystemExit("grammar scopeName must be source.turtly")
    if "trtl" not in grammar.get("fileTypes", []):
        raise SystemExit("grammar must list trtl as a file type")
    return [
        compile_rule(rule, f"patterns[{index}]")
        for index, rule in enumerate(grammar.get("patterns", []))
    ]


def location(text, position):
    line = text.count("\n", 0, position) + 1
    start = text.rfind("\n", 0, position)
    column = position - start
    return line, column


def scan(path, text, rules):
    position = 0
    length = len(text)
    while position < length:
        matched = False
        for rule in rules:
            if rule[0] == "match":
                match = rule[1].match(text, position)
                if match and match.end() > position:
                    position = match.end()
                    matched = True
                    break
                continue
            begin = rule[1].match(text, position)
            if not begin or begin.end() == position:
                continue
            position = begin.end()
            closed = False
            while position < length:
                inner_matched = False
                for inner in rule[3]:
                    inner_match = inner[1].match(text, position)
                    if inner_match and inner_match.end() > position:
                        position = inner_match.end()
                        inner_matched = True
                        break
                if inner_matched:
                    continue
                end = rule[2].match(text, position)
                if end and end.end() > position:
                    position = end.end()
                    closed = True
                    break
                position += 1
            if not closed:
                line, column = location(text, position)
                raise SystemExit(f"{path}: unclosed grammar region at {line}:{column}")
            matched = True
            break
        if matched:
            continue
        character = text[position]
        if character in " \t\r\n":
            position += 1
            continue
        line, column = location(text, position)
        raise SystemExit(
            f"{path}:{line}:{column}: no grammar rule matches {character!r}"
        )


def main():
    rules = load_rules()
    examples = sorted(EXAMPLES.glob("*.trtl"))
    if not examples:
        raise SystemExit(f"no examples found in {EXAMPLES}")
    for example in examples:
        scan(example.name, example.read_text(encoding="utf-8"), rules)
        print(f"ok {example.name}")
    print(f"checked {len(examples)} examples")
    return 0


if __name__ == "__main__":
    sys.exit(main())
