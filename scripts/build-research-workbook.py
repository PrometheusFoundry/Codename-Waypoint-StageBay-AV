#!/usr/bin/env python3
"""Build docs/research/feature-matrix.xlsx from the per-app CSVs.

Developer tool only (never shipped, no network). Needs openpyxl (MIT) for
writing the workbook. Run from the repository root:

    python3 scripts/build-research-workbook.py

The CSVs under docs/research/feature-matrix/ are the source of truth. This
script only reads them, normalises the Integration Method into the spec's
A/B/C classes, and writes one master sheet, one sheet per application, a
summary and the licensing questions.
"""
import csv
import datetime
import glob
import os
from collections import Counter, OrderedDict

from openpyxl import Workbook
from openpyxl.styles import Alignment, Font, PatternFill
from openpyxl.utils import get_column_letter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CSV_DIR = os.path.join(ROOT, "docs", "research", "feature-matrix")
LIC_CSV = os.path.join(ROOT, "docs", "research", "licensing-questions.csv")
OUT = os.path.join(ROOT, "docs", "research", "feature-matrix.xlsx")

# Longest prefix first. Class: A native, B external (API, protocol, file
# exchange), C repository, "-" studied only.
METHODS = [
    ("native or repository", "Native/Repository (mixed)", "A/C"),
    ("not planned", "Reference only", "-"),
    ("reference only", "Reference only", "-"),
    ("file exchange", "File exchange", "B"),
    ("repository", "Repository", "C"),
    ("protocol", "Protocol", "B"),
    ("native", "Native", "A"),
    ("api", "API", "B"),
]


def normalise(method):
    low = method.strip().lower()
    for prefix, name, cls in METHODS:
        if low.startswith(prefix):
            return name, cls
    return "UNCLASSIFIED", "?"


def load():
    apps = OrderedDict()
    for path in sorted(glob.glob(os.path.join(CSV_DIR, "*.csv"))):
        with open(path, newline="", encoding="utf-8-sig") as fh:
            rows = list(csv.reader(fh))
        apps[os.path.splitext(os.path.basename(path))[0]] = (rows[0], rows[1:])
    return apps


def style_header(ws, ncols):
    fill = PatternFill("solid", fgColor="1F3A5F")
    for c in range(1, ncols + 1):
        cell = ws.cell(row=1, column=c)
        cell.font = Font(bold=True, color="FFFFFF")
        cell.fill = fill
        cell.alignment = Alignment(wrap_text=True, vertical="top")
    ws.freeze_panes = "A2"


def fit(ws, widths):
    for i, w in enumerate(widths, 1):
        ws.column_dimensions[get_column_letter(i)].width = w
    for row in ws.iter_rows(min_row=2):
        for cell in row:
            cell.alignment = Alignment(wrap_text=True, vertical="top")


def main():
    apps = load()
    wb = Workbook()
    wb.properties.creator = "StageBay research"
    wb.properties.created = datetime.datetime(2026, 12, 20)
    wb.properties.modified = datetime.datetime(2026, 12, 20)

    readme = wb.active
    readme.title = "Read me"
    for line in [
        "StageBay reference software feature matrix (spec sections 24 to 26)",
        "Built from docs/research/feature-matrix/*.csv by scripts/build-research-workbook.py. Edit the CSVs, not this file.",
        "Columns follow section 26.5. Added: Class (A native, B external via API/protocol/file exchange, C repository, - studied only), Method (normalised), Source.",
        "Verification labels: Source-code verified, Documentation verified, Behaviour observed, Hands-on tested, Not yet verified. No row is Hands-on tested.",
        "Development Status describes StageBay, not the reference product.",
        "Summary counts are values computed at build time, not live formulas.",
    ]:
        readme.append([line])
    readme.column_dimensions["A"].width = 140

    header = None
    master_rows = []
    unclassified = []
    for app, (hdr, rows) in apps.items():
        header = header or hdr
        for r in rows:
            name, cls = normalise(r[6])
            if cls == "?":
                unclassified.append((app, r[2]))
            master_rows.append(r + [cls, name, app + ".csv"])
    ext = list(header) + ["Class (A/B/C)", "Method (normalised)", "Source"]

    summ = wb.create_sheet("Summary")
    summ.append(["Application", "Rows", "A native", "B external", "C repository", "Studied only", "Critical", "High", "Not Started", "In Progress", "Complete"])
    tot = Counter()
    for app in apps:
        rs = [r for r in master_rows if r[-1] == app + ".csv"]
        cls = Counter(r[-3] for r in rs)
        pr = Counter(r[8] for r in rs)
        st = Counter(r[9] for r in rs)
        vals = [len(rs), cls["A"] + cls["A/C"], cls["B"], cls["C"] + cls["A/C"], cls["-"], pr["Critical"], pr["High"], st["Not Started"], st["In Progress"], st["Complete"]]
        summ.append([rs[0][0]] + vals)
        tot.update(dict(enumerate(vals)))
    summ.append(["TOTAL"] + [tot[i] for i in range(10)])
    summ.append([])
    summ.append(["Mixed class A/C rows count in both A and C columns."])
    style_header(summ, 11)
    fit(summ, [30] + [13] * 10)

    master = wb.create_sheet("Master")
    master.append(ext)
    for r in master_rows:
        master.append(r)
    style_header(master, len(ext))
    master.auto_filter.ref = master.dimensions
    fit(master, [18, 16, 30, 48, 40, 28, 22, 22, 12, 13, 48, 9, 20, 20])

    for app, (hdr, rows) in apps.items():
        ws = wb.create_sheet(app[:31])
        ws.append(hdr)
        for r in rows:
            ws.append(r)
        style_header(ws, len(hdr))
        ws.auto_filter.ref = ws.dimensions
        fit(ws, [18, 16, 30, 48, 40, 28, 22, 22, 12, 13, 48])

    lic = wb.create_sheet("Licensing")
    with open(LIC_CSV, newline="", encoding="utf-8-sig") as fh:
        for r in csv.reader(fh):
            lic.append(r)
    style_header(lic, 6)
    fit(lic, [24, 28, 50, 22, 56, 56])

    wb.save(OUT)
    print("wrote", OUT, "rows", len(master_rows), "apps", len(apps))
    if unclassified:
        print("UNCLASSIFIED:", unclassified)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
