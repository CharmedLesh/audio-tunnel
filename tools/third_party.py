"""Writes THIRD_PARTY_LICENSES.txt: the open-source parts of both apps. Run from anywhere, after npm install in mobile/."""
import json, re, subprocess, sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LICENSE_FILE = re.compile(r"^(licen[sc]e|copying|notice|copyright|unlicense)([.\-_].*)?$", re.I)


def run(command, cwd):
    # npm ls exits with an error over harmless peer notes, so only the output matters.
    return subprocess.run(command, cwd=cwd, shell=True, capture_output=True, encoding="utf-8").stdout


def cargo():
    data = json.loads(run("cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc", ROOT / "pc"))
    for p in data["packages"]:
        if p["source"]:
            yield Path(p["manifest_path"]).parent, p["name"], p["version"], p["license"], f"https://crates.io/crates/{p['name']}/{p['version']}"


def npm():
    for line in run("npm ls --omit=dev --all --parseable", ROOT / "mobile").splitlines():
        folder = Path(line)
        if "node_modules" not in folder.parts:
            continue
        p = json.loads((folder / "package.json").read_text(encoding="utf-8"))
        yield folder, p["name"], p["version"], p.get("license"), f"https://www.npmjs.com/package/{p['name']}/v/{p['version']}"


def main():
    out = ["Audio Tunnel uses the open-source parts below. Each stays under its own licence, not under the one in LICENSE.",
           "The source of each part, unmodified, is at the address next to it.", ""]
    texts = defaultdict(set)
    for title, parts in (("Windows app", cargo()), ("iPhone app", npm())):
        out += [f"== {title} ==", ""]
        rows = set()
        for folder, name, version, licence, url in parts:
            rows.add(f"{name} {version} | {licence or 'see its licence file'} | {url}")
            for file in folder.iterdir():
                if file.is_file() and LICENSE_FILE.match(file.name):
                    text = file.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
                    texts[text].add(f"{name} {version}")
        assert rows, f"Nothing found for the {title}"
        out += sorted(rows, key=str.lower) + [""]
    template = (ROOT / "tools" / "expo-template-license.txt").read_text(encoding="utf-8").strip()
    texts[template].add("Expo project template (starting point of mobile/)")
    out += ["== Licence texts ==", ""]
    for text, names in sorted(texts.items(), key=lambda t: sorted(t[1])[0].lower()):
        out += ["-" * 80, ", ".join(sorted(names, key=str.lower)), "", text, ""]
    (ROOT / "THIRD_PARTY_LICENSES.txt").write_text("\n".join(out), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    sys.exit(main())
