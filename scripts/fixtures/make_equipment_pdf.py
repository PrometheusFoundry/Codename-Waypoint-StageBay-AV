"""Synthetic rental-style equipment pull sheets for crates/intake tests (ADR-0016).

SYNTHETIC data only: an invented show, no client, no real order. Run from the repo root:
    python3 scripts/fixtures/make_equipment_pdf.py
Needs reportlab. Writes:
- synthetic-equipment.pdf: 2 pages, a long heading block above the table, department section
  lines, a centred quantity, the header repeated on page 2, "Page N/2" footers.
- synthetic-equipment-lines.pdf: no table, "2 x Name" lines.
- synthetic-equipment-centred.pdf: every header centred over left-aligned text and
  right-aligned quantities, a wide gap inside one name, a name running under the next header.
"""
from reportlab.lib.pagesizes import letter
from reportlab.pdfgen import canvas

OUT = "crates/intake/tests/fixtures"
W, H = letter
HEADING = [
    "Location Exemple inc.",
    "1 rue Fictive, Montréal",
    "Liste de sortie no 0000",
    "Client : Client synthétique",
    "Événement : Gala fictif",
    "Salle : 000",
    "Montage : 2030-01-01",
    "Spectacle : 2030-01-02",
    "Démontage : 2030-01-03",
    "Chargé de projet : Personne Fictive",
    "Notes : aucune",
]
P1 = [
    ("VIDEO", None),
    ("Projecteur vidéo HD 20K lumens / Barco HDX W20", "2"),
    ("Lentille 1.3@1.8 pour projecteur Barco", "2"),
    ("Écran 9' x 16' avec rideaux de contour", "2"),
    ("Moniteur vidéo 55'' 4K avec pied", "3"),
    ("SDI 12g 25'", "12"),
    ("AUDIO", None),
    ("Console audio numérique / Exemple Q7", "1"),
    ("Microphone sans-fil main / Exemple M58", "4"),
]
P2 = [
    ("ÉCLAIRAGE", None),
    ("Lampe d'éclairage motorisée / Exemple Spot 700", "8"),
    ("DIVERS", None),
    ("Trépied pour caméra", "1"),
    ("Livraison en camion 20'", "1"),
    ("Machin inconnu ZX-9", "1"),
    ("Accessoire sans quantité", ""),
]


def table(c, y, rows):
    c.setFont("Helvetica-Bold", 9)
    c.drawCentredString(60, y, "Qté")
    c.drawString(100, y, "Description")
    c.drawString(460, y, "Notes")
    y -= 16
    for name, qty in rows:
        c.setFont("Helvetica-Bold" if qty is None else "Helvetica", 9)
        c.drawString(100, y, name)
        if qty:
            c.drawCentredString(60, y, qty)
        y -= 14


def footer(c, n):
    c.setFont("Helvetica", 8)
    c.drawCentredString(W / 2, 30, f"Page {n}/2")


c = canvas.Canvas(f"{OUT}/synthetic-equipment.pdf", pagesize=letter, invariant=1)
y = H - 50
c.setFont("Helvetica", 10)
for t in HEADING:
    c.drawString(40, y, t)
    y -= 14
table(c, y - 10, P1)
footer(c, 1)
c.showPage()
table(c, H - 50, P2)
footer(c, 2)
c.showPage()
c.save()

c = canvas.Canvas(f"{OUT}/synthetic-equipment-lines.pdf", pagesize=letter, invariant=1)
c.setFont("Helvetica", 10)
y = H - 50
for t in [
    "Gala fictif - 2 janvier 2030",
    "1001 rue Fictive",
    "2 x Projecteur vidéo HD / Barco HDX W20",
    "1 x Écran 9' x 16'",
    "4x Microphone lavalier",
    "Merci",
]:
    c.drawString(40, y, t)
    y -= 14
c.showPage()
c.save()

c = canvas.Canvas(f"{OUT}/synthetic-equipment-centred.pdf", pagesize=letter, invariant=1)
c.setFont("Helvetica-Bold", 9)
y = H - 50
for x, t in [(60, "Quantité"), (250, "Description"), (450, "Fabricant"), (540, "Notes")]:
    c.drawCentredString(x, y, t)
c.setFont("Helvetica", 9)
for qty, name, maker, note in [
    ("2", "Écran", "Exemple", "neuf"),
    ("12", "Projecteur vidéo      Barco HDX W20", "", ""),
    ("1", "Console audio numérique 48 voies avec boitier de transport noir", "Zed", ""),
    ("104", "Microphone lavalier", "Exemple", "piles"),
]:
    y -= 14
    c.drawRightString(75, y, qty)
    c.drawString(100, y, name)
    c.drawString(420, y, maker)
    c.drawString(520, y, note)
c.showPage()
c.save()
