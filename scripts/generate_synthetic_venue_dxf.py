"""Generate the SYNTHETIC demo venue drawing (DXF R2018, millimetres).

Dev-time only (requires `pip install ezdxf==1.4.5`, MIT). Every coordinate is
fabricated: a 30 m x 20 m room with a stage, a control booth rack, speakers,
a projector and a cable tray. No real venue or client data.
Expected values are listed in fixtures/synthetic/dxf/EXPECTED-venue.md.
"""
import sys
from pathlib import Path

import ezdxf

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "fixtures/synthetic/dxf")


def main():
    doc = ezdxf.new("R2018")
    doc.header["$INSUNITS"] = 4  # millimetres
    doc.header["$MEASUREMENT"] = 1
    for name, color in [("A-WALL", 8), ("A-STAGE", 5), ("AV-EQUIP", 3), ("AV-TRAY", 30), ("A-TEXT", 7)]:
        doc.layers.add(name, color=color)

    rack = doc.blocks.new("AV_RACK")
    rack.add_lwpolyline([(-300, -500), (300, -500), (300, 500), (-300, 500)], close=True)
    rack.add_attdef("TAG", (-300, -750), dxfattribs={"height": 200})
    rack.add_attdef("DESC", (-300, -1000), dxfattribs={"height": 150})
    spk = doc.blocks.new("AV_SPKR")
    spk.add_circle((0, 0), 300)
    spk.add_attdef("TAG", (-300, -650), dxfattribs={"height": 200})
    pj = doc.blocks.new("AV_PROJ")
    pj.add_lwpolyline([(-400, -250), (400, -250), (400, 250), (-400, 250)], close=True)
    pj.add_attdef("TAG", (-400, -550), dxfattribs={"height": 200})

    msp = doc.modelspace()
    # Room walls 30 m x 20 m, door gap on the south wall.
    msp.add_lwpolyline([(13000, 0), (0, 0), (0, 20000), (30000, 20000), (30000, 0), (17000, 0)],
                       dxfattribs={"layer": "A-WALL"})
    # Stage on the north wall.
    msp.add_lwpolyline([(9000, 16000), (21000, 16000), (21000, 20000), (9000, 20000)], close=True,
                       dxfattribs={"layer": "A-STAGE"})
    msp.add_text("SCENE", height=500, dxfattribs={"layer": "A-TEXT", "insert": (14000, 17800)})
    msp.add_text("SALLE DE BAL (SYNTHETIQUE)", height=600, dxfattribs={"layer": "A-TEXT", "insert": (2500, 3000)})

    def place(block, point, attribs):
        ref = msp.add_blockref(block, point, dxfattribs={"layer": "AV-EQUIP"})
        ref.add_auto_attribs(attribs)

    place("AV_RACK", (15000, 2000), {"TAG": "RACK-01", "DESC": "REGIE"})
    place("AV_SPKR", (8000, 17000), {"TAG": "SPK-L"})
    place("AV_SPKR", (22000, 17000), {"TAG": "SPK-R"})
    place("AV_PROJ", (15000, 9000), {"TAG": "PJ-01"})

    # Cable tray: west wall run and east wall run from the booth to the stage,
    # 500 mm inside the walls. Each vertex is a snap point.
    msp.add_lwpolyline([(15000, 2000), (15000, 500), (500, 500), (500, 17000), (8000, 17000)],
                       dxfattribs={"layer": "AV-TRAY"})
    msp.add_lwpolyline([(15000, 500), (29500, 500), (29500, 17000), (22000, 17000)],
                       dxfattribs={"layer": "AV-TRAY"})
    # Ceiling drop to the projector.
    msp.add_line((15000, 2000), (15000, 9000), dxfattribs={"layer": "AV-TRAY"})

    OUT.mkdir(parents=True, exist_ok=True)
    doc.saveas(OUT / "synthetic-venue-mm-r2018.dxf")


if __name__ == "__main__":
    main()
