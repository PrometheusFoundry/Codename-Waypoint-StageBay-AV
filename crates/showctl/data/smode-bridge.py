# I MISS CUE - PONT HTTP POUR SMODE (Community et autres editions)
#
# Installation :
#   1. Dans Smode, element "Python Script" a la racine du projet.
#   2. Coller tout ce fichier dedans.
#   3. Launch Mode = "At Every Update".
#   4. I MISS CUE : serveur type "HTTP API", 127.0.0.1, port 8081.
#
# Le pont imite l'API HTTP de Smode (celle des editions qui ont un Http Server).
# Tout tourne dans le fil principal de Smode, a chaque image, sans fil d'arriere-plan :
# lecture reseau non bloquante, donc aucun impact visible sur le framerate.
# Journal : C:\Users\<toi>\i_miss_cue_pont.log

import builtins
import json
import os
import socket
import time
from urllib.parse import parse_qs, urlsplit

BRIDGE_VERSION = 16
HOST = "127.0.0.1"           # "0.0.0.0" pour accepter I MISS CUE depuis un autre PC
PORT = 8081
ZERO = "00000000-0000-0000-0000-000000000000"
REFRESH_S = 10.0             # relecture de l'arbre du projet
LOG = os.path.join(os.path.expanduser("~"), "i_miss_cue_pont.log")


def log(*a):
    try:
        with open(LOG, "a", encoding="utf-8") as f:
            f.write(time.strftime("%H:%M:%S ") + " ".join(str(x) for x in a) + "\n")
    except Exception:
        pass


# ------------------------------------------------------------------ projet
SKIP = {"sourceElements", "sourcePointers", "preset", "parent", "parentElement", "parentElementInTree",
        "document", "mainAnimation", "transport", "script", "dynamicVariables", "uiState", "versions",
        "files", "fileDependencies", "referents", "worldMatrix", "colorLabel", "label", "activation",
        "loading", "solo", "editable", "liveStatus", "opacity", "blendingMode"}
SHORT = {"layers": "L", "masterScene": "M", "tools": "T", "modifiers": "D", "pipeline": "P", "topology": "O"}


def _is_elem(x):
    return hasattr(x, "getOilClassName")


def _as_list(v):
    if isinstance(v, (str, bytes, int, float, bool)) or v is None:
        return None
    try:
        lst = list(v)
    except Exception:
        try:
            lst = [v[i] for i in range(len(v))]
        except Exception:
            return None
    return [x[1] if isinstance(x, tuple) and len(x) == 2 else x for x in lst]


def _children(o, full=False):
    """Sous-elements. Rapide (scenes et layers) sauf si full=True (carte de diagnostic)."""
    out = []
    try:
        names = ([n for n in dir(o) if not n.startswith("_") and n not in SKIP] if full
                 else [n for n in ("masterScene", "layers", "tools") if hasattr(o, n)])
    except Exception:
        return out
    for n in names:
        try:
            v = getattr(o, n)
        except Exception:
            continue
        if callable(v) and not _is_elem(v):
            continue
        tag = SHORT.get(n, n)
        lst = [c for c in (_as_list(v) or []) if _is_elem(c)]
        if lst:
            out.extend(("%s%d" % (tag, i), c) for i, c in enumerate(lst))
        elif _is_elem(v) and not hasattr(v, "get"):
            out.append((tag, v))
    return out


def _label(o, fallback):
    for get in (lambda: o.label, lambda: o.getFriendlyName()):
        try:
            s = get()
            s = s.get() if hasattr(s, "get") else s
            s = str(s).strip()
            if s:
                return s
        except Exception:
            pass
    return fallback


def scan(B):
    """Trouve les scenes (activation), les timelines (mainAnimation) et les Parameter Banks."""
    found, scenes, banks, seen, alive = {}, {}, {}, set(), []
    tree = []
    t_start = time.time()
    full = bool(B.get("dump_tree"))

    def walk(o, path, depth):
        if o is None or depth > 10 or id(o) in seen or len(seen) > 3000:
            return
        seen.add(id(o))
        alive.append(o)          # garde l'objet en vie : sinon Python peut reutiliser son id
        if B.get("dump_tree") and depth <= 6:
            try:
                c = o.getOilClassName()
            except Exception:
                c = type(o).__name__
            tree.append("%s%s  [%s] %s" % ("  " * depth, path or "racine", c, _label(o, "")))
        ma = None
        if hasattr(o, "mainAnimation"):
            try:
                ma = o.mainAnimation
            except Exception:
                ma = None
        tid = None
        if ma is not None and hasattr(ma, "transport"):
            tid = "tl-" + (path or "root")
            found[tid] = {"elem": o, "anim": ma, "label": _label(o, "Timeline " + (path or "racine"))}
        try:
            klass = o.getOilClassName()
        except Exception:
            klass = ""
        if klass == "Scene" and path not in ("", "M") and hasattr(o, "activation"):
            scenes["sc-" + path] = {"elem": o, "label": _label(o, "Scene " + path), "tl": tid}
        if klass == "ParameterBank":
            states = []
            try:
                states = [x for x in (_as_list(o.states) or []) if _is_elem(x)]
            except Exception as e:
                log("states illisibles", path, e)
            params = []
            try:
                params = [x for x in (_as_list(o.parameters) or []) if _is_elem(x)]
            except Exception as e:
                log("parametres illisibles", path, e)
            bid = "pb-" + (path or "root")
            banks[bid] = {"elem": o, "label": _label(o, "Parameters"), "states": [
                {"uuid": "ps-%s-%d" % (path or "root", i), "elem": st, "index": i,
                 "label": _label(st, "Etat %d" % (i + 1))} for i, st in enumerate(states)],
                "params": [{"uuid": "pp-%s-%d" % (path or "root", i), "elem": pr,
                            "label": _label(pr, "Parametre %d" % (i + 1))} for i, pr in enumerate(params)]}
        for key, c in _children(o, full):
            walk(c, (path + "." if path else "") + key, depth + 1)

    # un seul point de depart, pour des ids stables (le 2e seulement si le 1er ne donne rien)
    for start in (lambda: script.document.content, lambda: script.rootElement):
        try:
            walk(start(), "", 0)
        except Exception as e:
            log("scan erreur", e)
        if found or scenes or banks:
            break
    uniq = found
    took = (time.time() - t_start) * 1000
    if took > 5 and not full:
        log("scan lent : %.0f ms" % took)
    if B.get("dump_tree"):
        B["dump_tree"] = False
        log("ARBRE (%d objets, %.0f ms) :\n" % (len(seen), (time.time() - t_start) * 1000) + "\n".join(tree[:400]))
    sig = lambda bk: {k: ([x["label"] for x in v["states"]], [x["label"] for x in v["params"]]) for k, v in bk.items()}
    if set(uniq) != set(B["tl"]) or set(scenes) != set(B.get("sc", {})) or sig(banks) != sig(B.get("pb", {})):
        log("timelines :", [(k, v["label"]) for k, v in uniq.items()])
        log("scenes :", [(k, v["label"]) for k, v in scenes.items()])
        log("parameter banks :", {v["label"]: {"etats": [x["label"] for x in v["states"]],
                                               "parametres": [x["label"] for x in v["params"]]} for v in banks.values()})
        for v in banks.values():
            for pr in v["params"][:3]:
                describe_param(pr)
        if banks and not B.get("bank_members_logged"):
            B["bank_members_logged"] = True
            b0 = next(iter(banks.values()))
            log("membres ParameterBank :", [m for m in dir(b0["elem"]) if not m.startswith("_")])
            try:
                n = b0["elem"].getNumVariables()
                log("variables ParameterBank :", [b0["elem"].getVariableName(i) for i in range(n)])
            except Exception as e:
                log("variables ParameterBank illisibles", e)
            if b0["states"]:
                st = b0["states"][0]["elem"]
                log("membres ParametersState :", [m for m in dir(st) if not m.startswith("_")])
                try:
                    n = st.getNumVariables()
                    log("variables ParametersState :", [st.getVariableName(i) for i in range(n)])
                except Exception as e:
                    log("variables ParametersState illisibles", e)
    B["tl"] = uniq
    B["sc"] = scenes
    B["pb"] = banks
    B["ps"] = {st["uuid"]: (bid, st) for bid, b in banks.items() for st in b["states"]}
    pp = {pr["uuid"]: (bid, pr) for bid, b in banks.items() for pr in b["params"]}
    # les ids sont des positions : un simple changement d'ordre garde les memes ids, d'ou les noms
    names = lambda d: {k: v["label"] for k, v in d.items()}
    if (names({k: x[1] for k, x in pp.items()}) != names({k: x[1] for k, x in B.get("pp", {}).items()})
            or names(scenes) != names(B.get("sc_prev", {}))):
        B["clip"] = {}
    B["sc_prev"] = dict(scenes)
    B["pp"] = pp
    B["last_scan"] = time.time()


# ---------------------------------------------------------------- commandes
def _num(v):
    try:
        return float(v.get())
    except Exception:
        return None


def fire(B, trig, name, fallback):
    """Declenche un Trigger Smode. La bonne methode est memorisee apres le 1er succes."""
    known = B.get("trigger_method")
    tries = ([known] if known else []) + ["trig", "trigger", "fire", "execute", "emit", "pulse", "__call__"]
    for m in tries:
        if not m:
            continue
        f = trig if m == "__call__" else getattr(trig, m, None)
        if not callable(f):
            continue
        try:
            f()
            if known != m:
                B["trigger_method"] = m
                log("methode Trigger :", m)
            return m
        except Exception as e:
            B.setdefault("trigger_errors", set()).add("%s:%s" % (m, type(e).__name__))
    if fallback:
        fallback()
        if not B.get("fallback_logged"):
            B["fallback_logged"] = True
            log("Trigger introuvable, mode secours (variables). Membres du Trigger :",
                [x for x in dir(trig) if not x.startswith("_")], B.get("trigger_errors"))
        return "fallback"
    raise RuntimeError("impossible de declencher " + name)


def timecode(B, tid):
    """Vrai si la timeline suit un timecode (Time Code > Enabled dans Smode)."""
    try:
        return bool(B["tl"][tid]["anim"].timeCode.enabled.get())
    except Exception:
        return False


def command(B, tid, state):
    t = B["tl"].get(tid)
    if t is None:
        return 404, {"error": "timeline inconnue", "id": tid}
    tr = t["anim"].transport
    fallbacks = {
        "play": lambda: tr.playing.set(True),
        "pause": lambda: tr.playing.set(False),
        "reset": lambda: tr.position.set(0.0),
        "finalize": lambda: tr.position.set(_num(tr.length) or 0.0),
        "next": None,
        "previous": None,
    }
    if state not in fallbacks:
        return 400, {"error": "state inconnu", "state": state}
    if timecode(B, tid):                 # le timecode decide de la position : on ne le contredit pas
        log("timecode", t["label"], state, "ignore")
        return 200, status(B, tid)
    how = fire(B, getattr(tr, state), state, fallbacks[state])
    log("cmd", t["label"], state, "via", how)
    return 200, status(B, tid)


def markers(B, tid):
    """Markers de la timeline : [{uuid, label, position, breaking}] (breaking = pause)."""
    out = []
    try:
        lst = _as_list(B["tl"][tid]["anim"].timeMarkers) or []
    except Exception:
        return out
    for i, m in enumerate(lst):
        if not _is_elem(m):
            continue
        d = {"uuid": "mk-%s~%d" % (tid[3:], i), "label": _label(m, "Marker %d" % (i + 1)),
             "class": "TimeMarker", "parentUuid": tid}
        for k in ("position", "breaking"):
            try:
                d[k] = _jsonable(getattr(m, k).get())
            except Exception:
                pass
        out.append(d)
    return sorted(out, key=lambda d: d.get("position") or 0)


def marker_play(B, mid):
    """Reprend la timeline a ce marker : place la tete de lecture sur le marker puis play."""
    left, _, idx = mid.partition("~")
    tid = "tl-" + left[3:]
    t = B["tl"].get(tid)
    if t is None or not idx.isdigit():
        return 404, {"error": "marker inconnu", "id": mid}
    try:
        m = (_as_list(t["anim"].timeMarkers) or [])[int(idx)]
    except Exception:
        return 404, {"error": "marker introuvable", "id": mid}
    if timecode(B, tid):
        log("timecode", t["label"], "marker", _label(m, idx), "ignore")
        return 200, status(B, tid)
    tr = t["anim"].transport
    how = "moveTimelineToMarker"
    try:
        m.moveTimelineToMarker.trig()
    except Exception:
        how = "position"
        tr.position.set(float(m.position.get()))
    fire(B, tr.play, "play", lambda: tr.playing.set(True))
    log("reprise", t["label"], "au marker", _label(m, idx), "via", how, "-> position", _num(tr.position))
    return 200, status(B, tid)


def status(B, tid):
    t = B["tl"][tid]
    tr = t["anim"].transport
    st = {}
    for k in ("playing",):
        try:
            st[k] = bool(getattr(tr, k).get())
        except Exception:
            st[k] = None
    for k in ("position", "length", "remainingTime"):
        st[k] = _num(getattr(tr, k)) if hasattr(tr, k) else None
    try:
        st["state"] = int(tr.state.get())
    except Exception:
        st["state"] = None
    st["timecode"] = timecode(B, tid)
    act = None
    try:
        act = _on(t["elem"])
    except Exception:
        pass
    return {"uuid": tid, "label": t["label"], "class": "TimelineCue", "activation": act, "transport": st}


def _act(elem):
    """Valeur brute Smode (ActivationState). Mesure sur Smode 10 : 0 = active, 2 = inactive."""
    try:
        v = elem.activation.get()
        return int(v)
    except Exception:
        return None


SEEN_ACT = set()


def _on(elem):
    raw = _act(elem)
    if raw is None:
        return None
    if raw not in (0, 2) and raw not in SEEN_ACT:
        SEEN_ACT.add(raw)
        log("valeur d'activation inconnue :", raw)
    return raw != 2


def scene_status(B, sid):
    t = B["sc"][sid]
    load = None
    try:
        load = int(t["elem"].loading.get())
    except Exception:
        pass
    return {"uuid": sid, "label": t["label"], "class": "Scene", "activation": _on(t["elem"]),
            "activationRaw": _act(t["elem"]), "loading": load,
            "animationUuid": t["tl"] or ZERO}


def set_flag(B, elem, var, val):
    """activation / loading : essaie booleen puis entier, et retient ce qui marche."""
    v = getattr(elem, var)
    before = _act(elem) if var == "activation" else None
    errs = []
    for cand in (bool(val), 1 if val else 0):
        try:
            v.set(cand)
            break
        except Exception as e:
            errs.append("%r:%s" % (cand, e))
    else:
        raise RuntimeError("set %s impossible : %s" % (var, errs))
    if not B.get("flag_logged"):
        B["flag_logged"] = True
        log("set", var, val, "avant", before, "erreurs", errs)
    return True


def _jsonable(v):
    if isinstance(v, (bool, int, float, str)) or v is None:
        return v
    try:
        return float(v)
    except Exception:
        return str(v)


VALUE_NAMES = ("value", "variable", "target", "parameter", "pointer", "activation", "source")


def value_accessor(pr):
    """Trouve l'objet qui porte la valeur du parametre (get/set). Memorise par classe."""
    if hasattr(pr, "get") and hasattr(pr, "set"):
        return "self", pr
    for n in VALUE_NAMES:
        if hasattr(pr, n):
            try:
                v = getattr(pr, n)
            except Exception:
                continue
            if hasattr(v, "get") and hasattr(v, "set"):
                return n, v
            # pointeur vers une variable : on descend d'un niveau
            for n2 in ("get", "value", "target"):
                try:
                    w = v.get() if n2 == "get" and callable(getattr(v, "get", None)) else getattr(v, n2, None)
                except Exception:
                    w = None
                if w is not None and hasattr(w, "get") and hasattr(w, "set"):
                    return n + "." + n2, w
    return None, None


def describe_param(pr):
    e = pr["elem"]
    try:
        klass = e.getOilClassName()
    except Exception:
        klass = type(e).__name__
    names = []
    try:
        names = [e.getVariableName(i) for i in range(e.getNumVariables())]
    except Exception:
        pass
    how, acc = value_accessor(e)
    val = None
    if acc is not None:
        try:
            val = _jsonable(acc.get())
        except Exception as x:
            val = "<err %s>" % x
    log("PARAMETRE", pr["label"], "| classe", klass, "| variables", names,
        "| membres", [m for m in dir(e) if not m.startswith("_")], "| valeur via", how, "=", val)
    for n in VALUE_NAMES:
        if hasattr(e, n):
            try:
                v = getattr(e, n)
                log("   ", n, "->", type(v).__name__, _jsonable(v.get()) if hasattr(v, "get") else "",
                    [m for m in dir(v) if not m.startswith("_")][:30])
            except Exception as x:
                log("   ", n, "-> err", x)


import re
TIME_RE = re.compile(r"(remaining|position|duration|length|time|progress|frame|loop)", re.I)


def _vars(o):
    try:
        return [o.getVariableName(i) for i in range(o.getNumVariables())]
    except Exception:
        return []


def find_time_vars(elem, depth=0, path="", out=None, seen=None, alive=None):
    """Cherche les variables de temps (position, duree, restant) sous un element (4 niveaux)."""
    out = [] if out is None else out
    seen = set() if seen is None else seen
    alive = [] if alive is None else alive          # garde les objets en vie : sinon leur id est reutilise
    if elem is None or depth > 4 or id(elem) in seen or len(seen) > 400:
        return out
    seen.add(id(elem))
    alive.append(elem)
    for n in _vars(elem):
        try:
            v = getattr(elem, n)
        except Exception:
            continue
        sub = (path + "." if path else "") + n
        if TIME_RE.search(n) and hasattr(v, "get"):
            try:
                out.append((sub, v, _jsonable(v.get())))
            except Exception:
                pass
        if _is_elem(v) and n not in ("label", "colorLabel"):
            find_time_vars(v, depth + 1, sub, out, seen, alive)
        lst = _as_list(v) if not hasattr(v, "get") or _is_elem(v) else None
        for k, x in enumerate((lst or [])[:6]):
            if _is_elem(x):
                find_time_vars(x, depth + 1, "%s[%d]" % (sub, k), out, seen, alive)
    return out


def pick_time(found):
    """Choisit (restant, position, duree) parmi les variables trouvees."""
    nums = [(p, v) for p, v, val in found if isinstance(val, (int, float)) and not isinstance(val, bool)]
    def first(rx):
        for p, v in nums:
            if re.search(rx, p.split(".")[-1], re.I):
                return p, v
        return None
    rem = first(r"^remaining")
    pos = first(r"^(position|currentTime|time|playTime|playheadPosition)$")
    dur = first(r"^(length|duration|totalTime|timeLength)$")
    return {"remaining": rem, "position": pos, "length": dur}


def clip_elements(B):
    """Tous les layers des scenes, par nom (pour retrouver le clip d'un parametre)."""
    by = {}
    def walk(o, depth):
        if o is None or depth > 6:
            return
        for x in (_as_list(getattr(o, "layers", None)) or []) if hasattr(o, "layers") else []:
            if _is_elem(x):
                by.setdefault(_label(x, ""), []).append(x)
                walk(x, depth + 1)
    for sc in B.get("sc", {}).values():
        walk(sc["elem"], 0)
    try:
        walk(script.document.content.masterScene, 0)
    except Exception:
        pass
    return by


DEREF = ("get", "getTarget", "lock", "getElement", "getPointee", "getObject", "target", "element", "pointee", "object", "value")


def deref(x, depth=0):
    """Ouvre un pointeur Smode (WeakPointer...) pour atteindre l'element vise."""
    if x is None or depth > 3:
        return None
    try:
        klass = x.getOilClassName() if _is_elem(x) else type(x).__name__
    except Exception:
        klass = type(x).__name__
    if _is_elem(x) and "Pointer" not in klass and _vars(x):
        return x
    for n in DEREF:
        if not hasattr(x, n):
            continue
        try:
            y = getattr(x, n)
            y = y() if callable(y) else y
        except Exception:
            continue
        if y is not None and y is not x:
            z = deref(y, depth + 1)
            if z is not None:
                return z
    return None


def link_clip(B, pid):
    """Relie un parametre a son clip et a ses variables de temps (une seule fois)."""
    cache = B.setdefault("clip", {})
    if pid in cache:
        return cache[pid]
    bid, pr = B["pp"][pid]
    e = pr["elem"]
    info = {"elem": None, "time": {}}
    # 1) la cible du parametre
    try:
        for k, t in enumerate(_as_list(e.targets) or []):
            if k == 0:
                log("CIBLE", pr["label"], "| classe", t.getOilClassName() if _is_elem(t) else type(t).__name__,
                    "| variables", _vars(t), "| membres", [m for m in dir(t) if not m.startswith("_")][:40])
            for n in ("target", "element", "object", "owner", "source", "pointer"):
                if hasattr(t, n) and info["elem"] is None:
                    try:
                        x = getattr(t, n)
                        if k == 0:
                            log("   cible.%s -> %s membres %s" % (n, type(x).__name__,
                                [m for m in dir(x) if not m.startswith("_")][:40]))
                        y = deref(x)
                        if y is not None:
                            info["elem"] = y
                            log("   clip de", pr["label"], "=", y.getOilClassName(), _label(y, "?"))
                    except Exception as err:
                        log("   cible.%s erreur" % n, err)
    except Exception as err:
        log("targets illisibles", pr["label"], err)
    # 2) sinon, par le nom du clip (dans l'ordre, pour les noms en double)
    if info["elem"] is None:
        name = pr["label"].split("->")[-1].strip()
        same = [q for q, (b, x) in sorted(B["pp"].items()) if x["label"].split("->")[-1].strip() == name]
        cands = clip_elements(B).get(name, [])
        k = same.index(pid) if pid in same else 0
        if cands:
            info["elem"] = cands[min(k, len(cands) - 1)]
            log("clip trouve par nom :", name, "(%d/%d)" % (k + 1, len(cands)))
    if info["elem"] is not None:
        tr = None                                   # chemin connu d'un clip video Smode
        try:
            tr = info["elem"].generator.transport
        except Exception:
            pass
        if tr is not None and all(hasattr(tr, n) for n in ("position", "length", "remainingTime")):
            info["transport"] = tr
            found = [("generator.transport." + n, getattr(tr, n), _jsonable(getattr(tr, n).get()))
                     for n in ("remainingTime", "position", "length")]
        else:
            found = find_time_vars(info["elem"])
        info["time"] = pick_time(found)
        log("TEMPS", pr["label"].split("->")[-1].strip(), "| candidats", [(p, val) for p, v, val in found][:25],
            "| choix", {k: (v[0] if v else None) for k, v in info["time"].items()})
    else:
        log("clip introuvable pour", pr["label"])
    cache[pid] = info
    return info


def clip_command(B, pid, state):
    """Boutons du clip d'un parametre : play, pause, reset (debut), finalize (fin)."""
    info = link_clip(B, pid)
    tr = info.get("transport")
    if tr is None:
        return 404, {"error": "pas de transport pour ce clip"}
    if state not in ("play", "pause", "reset", "finalize", "next", "previous"):
        return 400, {"error": "commande inconnue"}
    try:
        t = getattr(tr, state)
        t.trig() if hasattr(t, "trig") else t()
        log("clip", B["pp"][pid][1]["label"], ":", state)
        return 200, param_status(B, pid)
    except Exception as e:
        log("ECHEC clip", state, e)
        return 500, {"error": str(e)}


def clip_time(B, pid):
    t = link_clip(B, pid)["time"]
    val = {}
    for k in ("remaining", "position", "length"):
        if t.get(k):
            try:
                val[k] = float(t[k][1].get())
            except Exception:
                pass
    tr = link_clip(B, pid).get("transport")
    if tr is not None and hasattr(tr, "playing"):
        try:
            val["playing"] = bool(tr.playing.get())
        except Exception:
            pass
    if "remaining" not in val and "position" in val and "length" in val:
        val["remaining"] = max(0.0, val["length"] - val["position"])
    return val


def param_status(B, pid):
    bid, pr = B["pp"][pid]
    how, acc = value_accessor(pr["elem"])
    val = None
    if acc is not None:
        try:
            val = _jsonable(acc.get())
        except Exception:
            pass
    out = {"uuid": pid, "label": pr["label"], "class": "Parameter", "bank": B["pb"][bid]["label"],
           "value": val, "access": how}
    try:
        out.update(clip_time(B, pid))
    except Exception as err:
        log("temps illisible", pr["label"], err)
        B.setdefault("clip", {})[pid] = {"elem": None, "time": {}}
    return out


def set_param(B, pid, value):
    bid, pr = B["pp"][pid]
    how, acc = value_accessor(pr["elem"])
    if acc is None:
        log("ECHEC parametre", pr["label"], ": valeur introuvable")
        return 500, {"error": "valeur du parametre introuvable"}
    cur = None
    try:
        cur = acc.get()
    except Exception:
        pass
    cands = [value]
    if isinstance(value, bool):
        cands += [1 if value else 0]
    elif isinstance(value, (int, float)):
        cands += [float(value), bool(value)]
    errs = []
    for c in cands:
        try:
            acc.set(c)
            log("parametre", pr["label"], "=", value, "(avant", _jsonable(cur), ", via", how, ") ->", _jsonable(acc.get()))
            return 200, param_status(B, pid)
        except Exception as e:
            errs.append("%r:%s" % (c, e))
    log("ECHEC parametre", pr["label"], errs)
    return 500, {"error": "set impossible", "essais": errs}


def bank_index(bank):
    for name in ("currentStateIndex", "stateIndex", "currentState"):
        if hasattr(bank, name):
            try:
                v = getattr(bank, name)
                v = v.get() if hasattr(v, "get") else v
                return int(v)
            except Exception:
                pass
    return None


def apply_state(B, sid):
    """Applique un etat de Parameter Bank. Essaie plusieurs voies, retient celle qui marche."""
    bid, st = B["ps"][sid]
    bank, elem = B["pb"][bid]["elem"], st["elem"]
    tries = []
    for name in ("apply", "applyState", "recall", "load", "trigger", "activate"):   # trigger sur l'etat
        if hasattr(elem, name):
            tries.append(("etat." + name, getattr(elem, name)))
    for name in ("currentStateIndex", "stateIndex", "currentState"):                   # index sur la banque
        if hasattr(bank, name):
            tries.append(("banque." + name + "=i", (getattr(bank, name), st["index"])))
    known = B.get("state_method")
    tries.sort(key=lambda t: t[0] != known)
    errors = []
    for label, obj in tries:
        try:
            if isinstance(obj, tuple):
                obj[0].set(obj[1])
            elif hasattr(obj, "trig"):
                obj.trig()
            elif callable(obj):
                obj()
            elif hasattr(obj, "set"):
                obj.set(True)
            else:
                continue
            if known != label:
                B["state_method"] = label
                log("methode etat :", label)
            log("etat applique", B["pb"][bid]["label"], ">", st["label"], "via", label, "index banque", bank_index(bank))
            return 200, bank_status(B, bid)
        except Exception as e:
            errors.append("%s:%s" % (label, e))
    log("ECHEC etat", st["label"], errors)
    return 500, {"error": "impossible d'appliquer l'etat", "essais": errors}


def bank_status(B, bid):
    b = B["pb"][bid]
    return {"uuid": bid, "label": b["label"], "class": "ParameterBank", "currentStateIndex": bank_index(b["elem"]),
            "states": [x["label"] for x in b["states"]]}


SAFE_CALLS = set(DEREF) | {"getOilClassName", "getFriendlyName", "getNumVariables", "toString"}


def describe(x):
    d = {"type": type(x).__name__}
    try:
        d["class"] = x.getOilClassName()
    except Exception:
        pass
    d["label"] = _label(x, "") if _is_elem(x) else None
    d["variables"] = _vars(x)
    d["members"] = [m for m in dir(x) if not m.startswith("_")][:80]
    if hasattr(x, "get"):
        try:
            d["value"] = _jsonable(x.get())
        except Exception as e:
            d["value"] = "<%s>" % e
    lst = _as_list(x) if not hasattr(x, "get") or _is_elem(x) else None
    if lst is not None:
        d["len"] = len(lst)
    return d


def debug_walk(B, start, path):
    """Exploration en LECTURE SEULE : from=pp-..|sc-..|tl-..|doc, path=a.b.0.@get ..."""
    if start == "doc":
        x = script.document.content
    elif start in B.get("pp", {}):
        x = B["pp"][start][1]["elem"]
    elif start in B.get("sc", {}):
        x = B["sc"][start]["elem"]
    elif start in B.get("tl", {}):
        x = B["tl"][start]["elem"]
    else:
        return {"error": "depart inconnu"}
    for step in [p for p in path.split(".") if p]:
        try:
            if step.startswith("@"):
                if step[1:] not in SAFE_CALLS:
                    return {"error": "appel refuse : " + step}
                x = getattr(x, step[1:])()
            elif step.isdigit():
                x = (_as_list(x) or [])[int(step)]
            else:
                x = getattr(x, step)
        except Exception as e:
            return {"error": "%s : %s" % (step, e)}
    out = describe(x)
    out["children"] = {}
    for n in out["variables"][:60]:
        try:
            out["children"][n] = {k: v for k, v in describe(getattr(x, n)).items() if k != "members"}
        except Exception as e:
            out["children"][n] = str(e)
    return out


def route(B, method, target, body):
    u = urlsplit(target)
    path, q = u.path.rstrip("/"), parse_qs(u.query)
    parts = path.split("/")
    if method == "GET" and path == "/api/live/softwareVersion":
        name = "?"
        try:
            n = script.document.name
            name = n.get() if hasattr(n, "get") else n
        except Exception:
            pass
        return 200, {"program": "Smode Bridge (%s)" % name, "major": 1, "minor": BRIDGE_VERSION, "revision": 0}
    if method == "GET" and path == "/api/debug/tree":
        B["dump_tree"] = True
        scan(B)
        return 200, {"ok": True, "log": LOG}
    if method == "GET" and path == "/api/debug/walk":
        return 200, debug_walk(B, (q.get("from") or [""])[0], (q.get("path") or [""])[0])
    if method == "GET" and path == "/api/live/status":
        return 200, {"state": "running", "frame_rate": None}
    if method == "GET" and path == "/api/live/contents":
        if time.time() - B["last_scan"] > 0.5:
            scan(B)
        out = [{"uuid": sid, "label": t["label"], "animationUuid": t["tl"] or ZERO,
                "activation": _on(t["elem"]), "actions": markers(B, t["tl"]) if t["tl"] else [],
                "timecode": bool(t["tl"]) and timecode(B, t["tl"])}
               for sid, t in B["sc"].items()]
        used = {t["tl"] for t in B["sc"].values()}
        out += [{"uuid": ZERO, "label": t["label"], "animationUuid": tid, "activation": _on(t["elem"]),
                 "actions": markers(B, tid), "timecode": timecode(B, tid)} for tid, t in B["tl"].items() if tid not in used]
        for bid, b in B["pb"].items():
            out.append({"uuid": ZERO, "label": b["label"], "animationUuid": ZERO, "actions": [
                {"uuid": st["uuid"], "label": st["label"], "class": "ParametersState",
                 "parentUuid": bid, "parentLabel": b["label"]} for st in b["states"]],
                "parameterBanks": [{"uuid": bid, "label": b["label"], "parameters": [
                    dict(param_status(B, pr["uuid"]), parentUuid=bid, parentLabel=b["label"])
                    for pr in b["params"]]}]})
        return 200, out
    if method == "GET" and len(parts) == 5 and parts[3] == "objects":
        if parts[4] in B["pb"]:
            return 200, bank_status(B, parts[4])
        if parts[4] in B.get("pp", {}):
            return 200, param_status(B, parts[4])
        if parts[4] in B["sc"]:
            return 200, scene_status(B, parts[4])
        if parts[4] not in B["tl"]:
            return 404, {"error": "inconnu"}
        return 200, status(B, parts[4])
    if method == "POST" and len(parts) == 6 and parts[3] == "animations" and parts[5] == "trigger":
        if parts[4] in B["ps"]:
            return apply_state(B, parts[4])
        if parts[4] in B.get("pp", {}):
            return clip_command(B, parts[4], (q.get("state") or [""])[0])
        if parts[4].startswith("mk-"):
            return marker_play(B, parts[4])
        return command(B, parts[4], (q.get("state") or [""])[0])
    if method == "PATCH" and len(parts) == 5 and parts[3] == "objects":
        var = (q.get("variablePath") or [""])[0]
        if parts[4] in B.get("pp", {}):
            return set_param(B, parts[4], json.loads(body or b"{}").get("value"))
        t = B["sc"].get(parts[4]) or B["tl"].get(parts[4])
        if t is None or var not in ("activation", "loading"):
            return 404, {"error": "inconnu"}
        val = json.loads(body or b"{}").get("value")
        set_flag(B, t["elem"], var, val)
        log("patch", t["label"], var, val, "-> brut", _act(t["elem"]))
        return 200, scene_status(B, parts[4]) if parts[4] in B["sc"] else status(B, parts[4])
    return 404, {"error": "route inconnue", "path": path}


# ------------------------------------------------------- reseau non bloquant
def _respond(conn, code, obj):
    body = json.dumps(obj).encode()
    reason = {200: "OK", 400: "Bad Request", 404: "Not Found", 500: "Internal Server Error"}.get(code, "OK")
    head = ("HTTP/1.1 %d %s\r\nContent-Type: application/json\r\nContent-Length: %d\r\n"
            "Connection: close\r\n\r\n" % (code, reason, len(body))).encode()
    try:
        conn.setblocking(True)
        conn.settimeout(0.05)
        conn.sendall(head + body)
    except Exception:
        pass
    try:
        conn.close()
    except Exception:
        pass


def serve(B):
    while True:
        try:
            c, _ = B["sock"].accept()
        except (BlockingIOError, InterruptedError):
            break
        except OSError:
            break
        c.setblocking(False)
        B["conns"].append([c, b"", time.time()])
    keep = []
    for item in B["conns"]:
        c, buf, t0 = item
        closed = False
        try:
            while True:
                d = c.recv(65536)
                if not d:
                    closed = True
                    break
                buf += d
        except (BlockingIOError, InterruptedError):
            pass
        except OSError:
            closed = True
        item[1] = buf
        if b"\r\n\r\n" in buf:
            head, _, body = buf.partition(b"\r\n\r\n")
            lines = head.decode("latin-1").split("\r\n")
            cl = 0
            for ln in lines[1:]:
                if ln.lower().startswith("content-length:"):
                    cl = int(ln.split(":", 1)[1].strip() or 0)
            if len(body) >= cl:
                try:
                    method, target = lines[0].split(" ")[:2]
                    code, obj = route(B, method, target, body[:cl])
                except Exception as e:
                    code, obj = 500, {"error": "%s: %s" % (type(e).__name__, e)}
                    log("erreur requete", lines[0], code, obj)
                _respond(c, code, obj)
                continue
        if closed or time.time() - t0 > 3:
            try:
                c.close()
            except Exception:
                pass
            continue
        keep.append(item)
    B["conns"] = keep


# ------------------------------------------------------------ chaque image
def start():
    old = getattr(builtins, "_onebutton_bridge", None)
    if old:
        try:
            old["sock"].close()
        except Exception:
            pass
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind((HOST, PORT))
    s.listen(16)
    s.setblocking(False)
    B = {"version": BRIDGE_VERSION, "sock": s, "conns": [], "tl": {}, "last_scan": 0.0, "frames": 0, "dump_tree": False}
    builtins._onebutton_bridge = B
    log("=== pont demarre v%d sur %s:%d ===" % (BRIDGE_VERSION, HOST, PORT))
    scan(B)
    return B


B = getattr(builtins, "_onebutton_bridge", None)
if B is None or B.get("version") != BRIDGE_VERSION:
    try:
        B = start()
    except OSError as e:
        log("impossible d'ouvrir le port", PORT, e)
        B = None
if B is not None:
    B["frames"] += 1
    if time.time() - B["last_scan"] > REFRESH_S:
        scan(B)
    serve(B)
