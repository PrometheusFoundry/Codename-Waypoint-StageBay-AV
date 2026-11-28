"""Synthetic PDF pull sheets for crates/pullsheet tests (ADR-0006).

SYNTHETIC data only. Run from the repo root:
    python3 scripts/fixtures/make_pullsheet_pdf.py
Needs reportlab and pypdf. Writes:
- synthetic-pull.pdf: 2 pages, a title line, the header repeated on page 2,
  a right-aligned quantity, a line without destination, "Page N/2" footers.
- synthetic-pull-split.pdf: the Notes column printed on a page of its own
  (a table cut across pages in width).
- synthetic-pull-scan.pdf: a page with no text (stands in for a scan).
- synthetic-pull-locked.pdf: synthetic-pull.pdf behind a user password.
"""
import os
from reportlab.lib.pagesizes import letter
from reportlab.pdfgen import canvas
from pypdf import PdfReader, PdfWriter

OUT = "crates/pullsheet/tests/fixtures"
W, H = letter
# Column x positions (left edges); Qté is right-aligned at QTY_RIGHT.
COLS = [40, 110, 250, 330, 400, 470]
QTY_RIGHT = 290
HEAD = ["Item #", "Désignation", "Qté", "Départ", "Arrivée", "Type de câble"]
PAGES = [
    [
        ["SPK-L-01", "Enceinte gauche", "1", "RACK-01", "SPK-L", "XLR3"],
        ["PJ-01", "Projecteur salle 517", "2", "RACK-01", "PJ-01", "SDI"],
        ["MON-09", "Retour", "12", "RACK-01", "", "XLR3"],
    ],
    [
        ["SPK-R-01", "Enceinte droite", "1", "RACK-01", "SPK-R", "XLR3"],
        ["NET-04", "Réseau régie", "3", "RACK-02", "FOH", "Cat6"],
    ],
]


def row(c, y, cells, font="Helvetica", size=9):
    c.setFont(font, size)
    for i, (x, text) in enumerate(zip(COLS, cells)):
        if not text:
            continue
        if i == 2 and font == "Helvetica":
            c.drawRightString(QTY_RIGHT, y, text)
        else:
            c.drawString(x, y, text)


def footer(c, n, total):
    c.setFont("Helvetica", 8)
    c.drawCentredString(W / 2, 30, f"Page {n}/{total}")


def main_sheet(path):
    c = canvas.Canvas(path, pagesize=letter, invariant=1)
    c.setTitle("Tirage synthétique")
    for n, lines in enumerate(PAGES, 1):
        y = H - 50
        if n == 1:
            c.setFont("Helvetica-Bold", 14)
            c.drawString(40, y, "Tirage salle 517 - rév. 3")
            y -= 30
        row(c, y, HEAD, font="Helvetica-Bold")
        y -= 16
        for cells in lines:
            row(c, y, cells)
            y -= 14
        footer(c, n, len(PAGES))
        c.showPage()
    c.save()


def split_sheet(path):
    c = canvas.Canvas(path, pagesize=letter, invariant=1)
    y = H - 50
    row(c, y, HEAD, font="Helvetica-Bold")
    y -= 16
    for cells in PAGES[0]:
        row(c, y, cells)
        y -= 14
    c.showPage()
    y = H - 50
    c.setFont("Helvetica-Bold", 9)
    c.drawString(40, y, "Notes")
    c.setFont("Helvetica", 9)
    for note in ["gauche", "vérifier longueur", ""]:
        y -= 14
        if note:
            c.drawString(40, y, note)
    c.showPage()
    c.save()


def scan_sheet(path):
    c = canvas.Canvas(path, pagesize=letter, invariant=1)
    c.setFillGray(0.85)
    c.rect(40, 400, 500, 300, fill=1, stroke=0)
    c.showPage()
    c.save()


def locked_sheet(src, path):
    w = PdfWriter(clone_from=PdfReader(src))
    w.encrypt(user_password="synthetique", owner_password="synthetique-owner")
    with open(path, "wb") as f:
        w.write(f)


main = os.path.join(OUT, "synthetic-pull.pdf")
main_sheet(main)
split_sheet(os.path.join(OUT, "synthetic-pull-split.pdf"))
scan_sheet(os.path.join(OUT, "synthetic-pull-scan.pdf"))
locked_sheet(main, os.path.join(OUT, "synthetic-pull-locked.pdf"))
for f in sorted(os.listdir(OUT)):
    if f.endswith(".pdf"):
        print("wrote", os.path.join(OUT, f))
