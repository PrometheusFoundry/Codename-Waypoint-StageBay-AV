"""Synthetic Excel/OpenDocument pull sheets for crates/pullsheet tests.

SYNTHETIC data only. Run from the repo root:
    python3 scripts/fixtures/make_pullsheet_workbooks.py
Needs openpyxl and LibreOffice (soffice). LibreOffice recalculates the
formulas and saves their values, as Excel does, then writes .xls and .ods.
"""
import datetime, os, shutil, subprocess, sys, tempfile
import openpyxl

OUT = "crates/pullsheet/tests/fixtures"
wb = openpyxl.Workbook()
ws = wb.active
ws.title = "Tirage"
ws.append(["Item #", "Désignation", "Qté", "Départ", "Arrivée", "Type", "Date", "Notes"])
ws.append(["SPK-L-01", "Enceinte gauche", 1, "RACK-01", "SPK-L", "XLR3", datetime.date(2026, 12, 5), "gauche"])
ws.append(["PJ-01", "Projecteur", "=1+1", "RACK-01", "PJ-01", "SDI", None, None])
ws.append(["MON-09", "Retour", 1.5, "RACK-01", None, "XLR3", None, None])
ws.append([None] * 8)
ws.append([1001, "Câble numéroté", 1, "RACK-01", "SPK-R", "XLR3", None, None])
ws.append(["ERR-1", "Erreur", "=1/0", "RACK-01", "SPK-R", "XLR3", None, None])
hidden = wb.create_sheet("Notes")
hidden.append(["brouillon"])
hidden.sheet_state = "hidden"
other = wb.create_sheet("Résumé")
other.append(["Câble", "De", "À"])
other.append(["SUM-1", "FOH", "STG"])
tmp = tempfile.mkdtemp()
src = os.path.join(tmp, "src.xlsx")
wb.save(src)
for ext, flt in [("xlsx", "Calc MS Excel 2007 XML"), ("xls", "MS Excel 97"), ("ods", "calc8")]:
    d = os.path.join(tmp, ext)
    os.makedirs(d)
    subprocess.run(["soffice", "--headless", "--convert-to", f"{ext}:{flt}", "--outdir", d, src],
                   check=True, capture_output=True)
    shutil.copy(os.path.join(d, f"src.{ext}"), os.path.join(OUT, f"synthetic-pull.{ext}"))
    print("wrote", os.path.join(OUT, f"synthetic-pull.{ext}"))
shutil.rmtree(tmp)
