"""Generate the synthetic DXF fixtures used by the CAD ingestion spike.

Dev-time only (requires `pip install ezdxf`, MIT). The shipped application never
runs this. Every coordinate here is fabricated; expected lengths are hand
calculated in fixtures/synthetic/dxf/EXPECTED.md.
"""
import sys
from pathlib import Path

import ezdxf

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "fixtures/synthetic/dxf")


def add_blocks(doc):
    rack = doc.blocks.new("AV_RACK")
    rack.add_polyline2d([(0, 0), (600, 0), (600, 1000), (0, 1000)], close=True)
    rack.add_attdef("TAG", (0, -150), dxfattribs={"height": 100})
    rack.add_attdef("DESC", (0, -300), dxfattribs={"height": 100})
    spk = doc.blocks.new("AV_SPKR")
    spk.add_circle((0, 0), 250)
    spk.add_attdef("TAG", (0, -400), dxfattribs={"height": 100})


def add_layers(doc):
    doc.layers.add("A-WALL", color=8)
    doc.layers.add("AV-EQUIP", color=3)
    doc.layers.add("AV-CABLE-ROUTE", color=1)


def place(msp, block, point, attribs):
    ref = msp.add_blockref(block, point, dxfattribs={"layer": "AV-EQUIP"})
    ref.add_auto_attribs(attribs)
    return ref


def ballroom_mm_r2018():
    doc = ezdxf.new("R2018")
    doc.header["$INSUNITS"] = 4  # millimetres
    doc.header["$MEASUREMENT"] = 1  # metric
    add_layers(doc)
    add_blocks(doc)
    msp = doc.modelspace()
    msp.add_lwpolyline([(-2000, -2000), (20000, -2000), (20000, 12000), (-2000, 12000)],
                       close=True, dxfattribs={"layer": "A-WALL"})
    place(msp, "AV_RACK", (0, 0), {"TAG": "RACK-01", "DESC": "FOH rack"})
    place(msp, "AV_SPKR", (12000, 8000), {"TAG": "SPK-01"})
    place(msp, "AV_SPKR", (10000, 4000), {"TAG": "SPK-02"})
    # R-A: orthogonal route, 8000 + 12000 = 20000 mm
    msp.add_lwpolyline([(0, 0), (0, 8000), (12000, 8000)], dxfattribs={"layer": "AV-CABLE-ROUTE"})
    # R-B: 4000 straight, semicircle (bulge 1, chord 4000 -> r 2000 -> pi*2000), 6000 straight
    msp.add_lwpolyline([(0, 0, 0), (4000, 0, 1), (4000, 4000, 0), (10000, 4000, 0)],
                       format="xyb", dxfattribs={"layer": "AV-CABLE-ROUTE"})
    # R-C: vertical rise as a 3D LINE, 6000 mm
    msp.add_line((0, 0, 0), (0, 0, 6000), dxfattribs={"layer": "AV-CABLE-ROUTE"})
    # Unsupported on purpose: spline routes must be reported, never measured or guessed
    msp.add_spline([(0, 0), (3000, 2000), (6000, 0), (9000, 2000)], dxfattribs={"layer": "AV-CABLE-ROUTE"})
    doc.saveas(OUT / "synthetic-ballroom-mm-r2018.dxf")


def ballroom_r12_no_units():
    doc = ezdxf.new("R12")
    add_layers(doc)
    add_blocks(doc)
    msp = doc.modelspace()
    place(msp, "AV_RACK", (0, 0), {"TAG": "RACK-01", "DESC": "FOH rack"})
    place(msp, "AV_SPKR", (40, 30), {"TAG": "SPK-01"})
    # Old-style 2D POLYLINE: 30 + 40 = 70 drawing units, real-world unit unknown
    msp.add_polyline2d([(0, 0), (0, 30), (40, 30)], dxfattribs={"layer": "AV-CABLE-ROUTE"})
    doc.saveas(OUT / "synthetic-ballroom-r12-no-units.dxf")


def unitless_r2018():
    doc = ezdxf.new("R2018")
    doc.header["$INSUNITS"] = 0  # explicitly unitless
    add_layers(doc)
    msp = doc.modelspace()
    msp.add_lwpolyline([(0, 0), (3, 4)], dxfattribs={"layer": "AV-CABLE-ROUTE"})  # 5 units
    doc.saveas(OUT / "synthetic-unitless-r2018.dxf")


def edge_cases_r2018():
    """Inputs that must NOT produce a measured length (found in the Sonnet review)."""
    doc = ezdxf.new("R2018")
    doc.header["$INSUNITS"] = 4
    add_layers(doc)
    route = {"layer": "AV-CABLE-ROUTE"}
    msp = doc.modelspace()
    # 2D POLYLINE whose vertex Z is non-zero: Z is not geometry for 2D, length must be 3000
    pl = msp.add_polyline2d([(0, 0), (3000, 0)], dxfattribs=route)
    pl.vertices[1].dxf.location = (3000, 0, 4000)
    # Polyface mesh on the route layer: not a path
    mesh = msp.add_polyface(dxfattribs=route)
    mesh.append_face([(0, 0, 0), (1000, 0, 0), (1000, 1000, 0), (0, 1000, 0)])
    # Spline-fit 2D POLYLINE: vertices are a control frame, not a path
    sf = msp.add_polyline2d([(0, 0), (1000, 0), (1000, 1000)], dxfattribs=route)
    sf.dxf.flags = sf.dxf.flags | 4
    # Closed single-vertex LWPOLYLINE: zero length, must warn
    msp.add_lwpolyline([(500, 500)], close=True, dxfattribs=route)
    # Route geometry inside a block definition, inserted once
    blk = doc.blocks.new("ROUTE_BLOCK")
    blk.add_lwpolyline([(0, 0), (2000, 0)], dxfattribs=route)
    msp.add_blockref("ROUTE_BLOCK", (0, 5000), dxfattribs={"layer": "AV-EQUIP", "xscale": 2, "yscale": 2})
    # Route line in paper space: length in paper units, metres unresolved
    doc.layouts.get("Layout1").add_line((0, 0), (100, 0), dxfattribs=route)
    doc.saveas(OUT / "synthetic-edge-cases-r2018.dxf")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    ballroom_mm_r2018()
    ballroom_r12_no_units()
    unitless_r2018()
    edge_cases_r2018()
    print(f"ezdxf {ezdxf.__version__}: wrote fixtures to {OUT}")
