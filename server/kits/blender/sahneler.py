# Hazır 3B sahneler. Blender içinde çalışır:
#   blender --background --factory-startup --python sahneler.py -- isler.json
# isler.json: {"isler": [{"sahne", "renk", "sure", "fps", "en", "boy", "klasor", "kare"?}]}
# "kare" (0-1) verilirse yalnız o andaki tek kare çizilir. Yapay zekâ bu dosyayı değiştirmez, yalnız sahne ve renk adını seçer.
import json
import math
import os
import random
import sys
import time

import bpy
import numpy as np
from mathutils import Matrix, Vector, noise
from mathutils.geometry import interpolate_bezier

# üst gök, ufuk, güneş rengi, vurgu rengi, ortam gücü
RENKLER = {
    "safak": ((0.10, 0.16, 0.36), (0.95, 0.50, 0.32), (1.0, 0.66, 0.40), (1.0, 0.72, 0.42), 0.8),
    "gunduz": ((0.12, 0.34, 0.68), (0.62, 0.78, 0.90), (1.0, 0.94, 0.82), (1.0, 0.86, 0.50), 1.0),
    "aksam": ((0.10, 0.07, 0.24), (0.80, 0.28, 0.20), (1.0, 0.45, 0.22), (1.0, 0.55, 0.28), 0.7),
    "gece": ((0.006, 0.012, 0.045), (0.05, 0.10, 0.24), (0.62, 0.76, 1.0), (1.0, 0.74, 0.38), 0.6),
}


# ---- Yardımcılar ----

def yumusak(x):
    x = max(0.0, min(1.0, x))
    return x * x * (3 - 2 * x)


def karis(a, b, k):
    return tuple(x + (y - x) * k for x, y in zip(a, b))


def koy(nesne):
    bpy.context.scene.collection.objects.link(nesne)
    return nesne


def ag(ad, noktalar, yuzler, mat=None, puruzsuz=True):
    m = bpy.data.meshes.new(ad)
    m.from_pydata([tuple(p) for p in noktalar], [], [tuple(y) for y in yuzler])
    m.update()
    if puruzsuz:
        m.polygons.foreach_set("use_smooth", [True] * len(m.polygons))
    if mat:
        m.materials.append(mat)
    return koy(bpy.data.objects.new(ad, m))


def izgara(ad, en, boy, nx, ny, yukseklik=None, mat=None):
    xs, ys = np.linspace(-en / 2, en / 2, nx), np.linspace(-boy / 2, boy / 2, ny)
    n = [(x, y, yukseklik(x, y) if yukseklik else 0.0) for y in ys for x in xs]
    f = [(j * nx + i, j * nx + i + 1, (j + 1) * nx + i + 1, (j + 1) * nx + i) for j in range(ny - 1) for i in range(nx - 1)]
    return ag(ad, n, f, mat)


def torna(ad, profil, mat, dilim=64):
    """(yarıçap, z) çizgisini eksen çevresinde döndürür."""
    n = [(r * math.cos(2 * math.pi * k / dilim), r * math.sin(2 * math.pi * k / dilim), z) for r, z in profil for k in range(dilim)]
    f = [(j * dilim + k, j * dilim + (k + 1) % dilim, (j + 1) * dilim + (k + 1) % dilim, (j + 1) * dilim + k) for j in range(len(profil) - 1) for k in range(dilim)]
    return ag(ad, n, f, mat)


def yumusat(profil, kat=6):
    """Köşeli çizgiyi Catmull-Rom ile yuvarlar."""
    p, out = [profil[0], *profil, profil[-1]], []
    for i in range(1, len(p) - 2):
        for k in range(kat):
            t = k / kat
            out.append(tuple(max(0.001, v) if j == 0 else v for j, v in enumerate(
                0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3) for a, b, c, d in zip(p[i - 1], p[i], p[i + 1], p[i + 2]))))
    return out + [profil[-1]]


def kure(ad, r, mat, yer=(0, 0, 0), dilim=96):
    profil = [(max(1e-4, r * math.sin(math.pi * i / (dilim // 2))), -r * math.cos(math.pi * i / (dilim // 2))) for i in range(dilim // 2 + 1)]
    o = torna(ad, profil, mat, dilim)
    o.location = yer
    return o


def parcalar(ad, yerler, boylar, mat, renkler=None):
    """Çok sayıda küçük dörtyüzlü; tek ağ olduğu için hızlı çizilir."""
    k = np.array([(1, 1, 1), (1, -1, -1), (-1, 1, -1), (-1, -1, 1)], float) / math.sqrt(3)
    yerler, boylar = np.asarray(yerler, float), np.asarray(boylar, float)
    n = (yerler[:, None, :] + k[None] * boylar[:, None, None]).reshape(-1, 3)
    f = np.array([(0, 1, 2), (0, 3, 1), (0, 2, 3), (1, 3, 2)])
    f = (np.arange(len(yerler))[:, None, None] * 4 + f[None]).reshape(-1, 3)
    o = ag(ad, n.tolist(), f.tolist(), mat, False)
    if renkler is not None:
        a = o.data.color_attributes.new("renk", "FLOAT_COLOR", "POINT")
        dolu = np.ones((len(yerler), 4, 4))
        dolu[:, :, :3] = np.asarray(renkler, float)[:, None, :]
        a.data.foreach_set("color", dolu.ravel())
    return o


def cizgi(ad, noktalar, kalinlik, mat, incelme=None):
    c = bpy.data.curves.new(ad, "CURVE")
    c.dimensions, c.bevel_depth, c.bevel_resolution, c.resolution_u, c.use_fill_caps = "3D", kalinlik, 4, 16, True
    s = c.splines.new("BEZIER")
    s.bezier_points.add(len(noktalar) - 1)
    for i, (b, p) in enumerate(zip(s.bezier_points, noktalar)):
        b.co, b.handle_left_type, b.handle_right_type = p, "AUTO", "AUTO"
        b.radius = incelme(i / (len(noktalar) - 1)) if incelme else 1.0
    c.materials.append(mat)
    return koy(bpy.data.objects.new(ad, c))


class Dugum:
    """Malzeme düğümlerini kısa yazmak için."""

    def __init__(self, agac):
        self.a = agac
        agac.nodes.clear()

    def yeni(self, tur, girdiler=None, **ozellik):
        n = self.a.nodes.new(tur)
        for k, v in ozellik.items():
            setattr(n, k, v)
        for k, v in (girdiler or {}).items():
            if isinstance(v, bpy.types.NodeSocket):
                self.a.links.new(v, n.inputs[k])
            else:
                n.inputs[k].default_value = (*v, 1.0) if isinstance(v, tuple) and len(v) == 3 and n.inputs[k].type == "RGBA" else v
        return n

    def rampa(self, giris, duraklar):
        n = self.yeni("ShaderNodeValToRGB", {0: giris})
        r = n.color_ramp
        while len(r.elements) > 1:
            r.elements.remove(r.elements[0])
        r.elements[0].position, r.elements[0].color = duraklar[0][0], (*duraklar[0][1], 1)
        for yer, renk in duraklar[1:]:
            r.elements.new(yer).color = (*renk, 1)
        return n.outputs[0]

    def bitir(self, yuzey, dunya=False):
        self.yeni("ShaderNodeOutputWorld" if dunya else "ShaderNodeOutputMaterial", {"Surface": yuzey})


def malzeme(ad, renk, puruz=0.6, metal=0.0, isik=0.0, isik_renk=None):
    m = bpy.data.materials.new(ad)
    d = Dugum(m.node_tree)
    b = d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": tuple(renk), "Roughness": puruz, "Metallic": metal,
                                            "Emission Color": tuple(isik_renk or renk), "Emission Strength": isik})
    d.bitir(b.outputs[0])
    return m


def parlak(ad, renk, guc, nitelik=False):
    m = bpy.data.materials.new(ad)
    d = Dugum(m.node_tree)
    c = d.yeni("ShaderNodeVertexColor", layer_name="renk").outputs[0] if nitelik else tuple(renk)
    d.bitir(d.yeni("ShaderNodeEmission", {"Color": c, "Strength": guc}).outputs[0])
    return m


def saydam(m):
    m.surface_render_method = "BLENDED"
    m.use_transparent_shadow = True
    return m


def kenar_isigi(ad, renk, guc, us=3.0, ters=False):
    """Kenarda parlayan, ortası saydam kabuk: hava tabakası ve cam için."""
    m = saydam(bpy.data.materials.new(ad))
    d = Dugum(m.node_tree)
    yuz = d.yeni("ShaderNodeLayerWeight", {"Blend": 0.5}).outputs["Facing"]
    if ters:
        yuz = d.yeni("ShaderNodeMath", {0: 1.0, 1: yuz}, operation="SUBTRACT").outputs[0]
    k = d.yeni("ShaderNodeMath", {0: yuz, 1: us}, operation="POWER").outputs[0]
    e = d.yeni("ShaderNodeEmission", {"Color": tuple(renk), "Strength": guc}).outputs[0]
    t = d.yeni("ShaderNodeBsdfTransparent").outputs[0]
    d.bitir(d.yeni("ShaderNodeMixShader", {0: k, 1: t, 2: e}).outputs[0])
    return m


def gok(renk, guc=None, yildiz=0, duz=None):
    ust, ufuk, _, _, ortam = RENKLER[renk]
    d = Dugum(bpy.context.scene.world.node_tree)
    if duz:
        d.bitir(d.yeni("ShaderNodeBackground", {"Color": duz, "Strength": guc or 1.0}).outputs[0], True)
    else:
        z = d.yeni("ShaderNodeSeparateXYZ", {0: d.yeni("ShaderNodeTexCoord").outputs["Generated"]}).outputs[2]
        c = d.rampa(z, [(0.0, ufuk), (0.06, ufuk), (0.22, karis(ufuk, ust, 0.55)), (0.6, ust)])
        d.bitir(d.yeni("ShaderNodeBackground", {"Color": c, "Strength": guc or ortam}).outputs[0], True)
    if yildiz:
        yildizlar(yildiz)


def yildizlar(sayi, r=160, yarim=False):
    z = random.Random(7)
    yer, boy, renk = [], [], []
    while len(yer) < sayi:
        v = Vector((z.gauss(0, 1), z.gauss(0, 1), z.gauss(0, 1))).normalized()
        if yarim and v.z < 0.05:
            continue
        p = z.random() ** 5
        yer.append(v * r)
        boy.append(r * (0.0009 + 0.0022 * p))
        renk.append([c * (0.7 + 2.6 * p) for c in karis((0.75, 0.85, 1.0), (1.0, 0.85, 0.7), z.random())])
    return parcalar("yildizlar", yer, boy, parlak("yildiz", (1, 1, 1), 1.6, True), renk)


def isik(tur, guc, renk, yer=(0, 0, 0), hedef=None, boyut=1.0, golge=True):
    l = bpy.data.lights.new("isik", tur)
    l.energy, l.color, l.use_shadow = guc, renk, golge
    if tur == "SUN":
        l.angle = math.radians(boyut)
    elif tur == "AREA":
        l.size = boyut
    else:
        l.shadow_soft_size = boyut
    o = koy(bpy.data.objects.new("isik", l))
    o.location = yer
    if hedef is not None:
        o.rotation_euler = (Vector(hedef) - Vector(yer)).to_track_quat("-Z", "Y").to_euler()
    return o


def kamera(yer, hedef, mercek=45, kayma=-0.10, odak=None, acik=2.8):
    """kayma: konuyu yukarı alır, altyazı bandı sakin kalır."""
    k = bpy.context.scene.camera
    if not k:
        k = koy(bpy.data.objects.new("kamera", bpy.data.cameras.new("kamera")))
        bpy.context.scene.camera = k
        k.data.sensor_fit, k.data.clip_end = "VERTICAL", 2000
    k.location = yer
    k.rotation_euler = (Vector(hedef) - Vector(yer)).to_track_quat("-Z", "Y").to_euler()
    k.data.lens, k.data.shift_y = mercek, kayma
    if odak:
        k.data.dof.use_dof, k.data.dof.focus_distance, k.data.dof.aperture_fstop = True, odak, acik
    return k


def sisli(ad, renk_soketi, ufuk, yakin, uzak, puruz=0.9):
    """Uzaklaştıkça ufuk rengine karışan yüzey."""
    m = bpy.data.materials.new(ad)
    d = Dugum(m.node_tree)
    b = d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": renk_soketi(d), "Roughness": puruz}).outputs[0]
    u = d.yeni("ShaderNodeCameraData").outputs["View Distance"]
    k = d.yeni("ShaderNodeMapRange", {0: u, 1: yakin, 2: uzak}).outputs[0]
    e = d.yeni("ShaderNodeEmission", {"Color": tuple(ufuk), "Strength": 1.0}).outputs[0]
    d.bitir(d.yeni("ShaderNodeMixShader", {0: k, 1: b, 2: e}).outputs[0])
    return m


def sisle(m, renk, yakin, uzak):
    """Var olan malzemeyi uzakta ufuk rengine karıştırır; yer ile gök arasında sert çizgi kalmaz."""
    a = m.node_tree
    son = next(n for n in a.nodes if n.type == "OUTPUT_MATERIAL")
    yuzey = son.inputs["Surface"].links[0].from_socket
    k = a.nodes.new("ShaderNodeMapRange")
    k.inputs[1].default_value, k.inputs[2].default_value = yakin, uzak
    a.links.new(a.nodes.new("ShaderNodeCameraData").outputs["View Distance"], k.inputs[0])
    e, b = a.nodes.new("ShaderNodeEmission"), a.nodes.new("ShaderNodeMixShader")
    e.inputs[0].default_value = (*renk, 1)
    for kaynak, hedef in ((k.outputs[0], b.inputs[0]), (yuzey, b.inputs[1]), (e.outputs[0], b.inputs[2]), (b.outputs[0], son.inputs["Surface"])):
        a.links.new(kaynak, hedef)
    return m


# ---- Sahneler: kurar ve kare(t, u) işlevini döndürür; t saniye, u çekimin 0-1 arası yeri ----

def dunya(renk):
    _, ufuk, gunes, _, _ = RENKLER[renk]
    gok(renk, 1.0, 1500, duz=(0.0015, 0.003, 0.010))
    m = bpy.data.materials.new("yer")
    d = Dugum(m.node_tree)
    yer = d.yeni("ShaderNodeTexCoord").outputs["Object"]
    kara = d.yeni("ShaderNodeTexNoise", {"Vector": yer, "Scale": 1.15, "Detail": 12.0, "Roughness": 0.58}).outputs[0]
    ince = d.yeni("ShaderNodeTexNoise", {"Vector": yer, "Scale": 5.0, "Detail": 8.0}).outputs[0]
    maske = d.rampa(kara, [(0.515, (0, 0, 0)), (0.53, (1, 1, 1))])
    toprak = d.rampa(ince, [(0.35, (0.035, 0.12, 0.035)), (0.52, (0.12, 0.17, 0.06)), (0.68, (0.34, 0.25, 0.14))])
    su = d.rampa(kara, [(0.30, (0.004, 0.018, 0.075)), (0.51, (0.012, 0.10, 0.20))])
    c = d.yeni("ShaderNodeMix", {0: maske, 6: su, 7: toprak}, data_type="RGBA").outputs[2]
    p = d.rampa(maske, [(0.0, (0.28,) * 3), (1.0, (0.9,) * 3)])
    d.bitir(d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": c, "Roughness": p}).outputs[0])
    yerkure = kure("yerkure", 2.0, m, dilim=160)
    m = saydam(bpy.data.materials.new("bulut"))
    d = Dugum(m.node_tree)
    yer = d.yeni("ShaderNodeMapping", {0: d.yeni("ShaderNodeTexCoord").outputs["Object"], "Scale": (1.0, 1.0, 1.9)}).outputs[0]
    n = d.yeni("ShaderNodeTexNoise", {"Vector": yer, "Scale": 1.7, "Detail": 12.0, "Roughness": 0.62, "Distortion": 0.7}).outputs[0]
    k = d.rampa(n, [(0.50, (0, 0, 0)), (0.72, (0.95,) * 3)])
    b = d.yeni("ShaderNodeBsdfDiffuse", {"Color": (0.95, 0.96, 1.0)}).outputs[0]
    d.bitir(d.yeni("ShaderNodeMixShader", {0: k, 1: d.yeni("ShaderNodeBsdfTransparent").outputs[0], 2: b}).outputs[0])
    bulut = kure("bulut", 2.025, m, dilim=160)
    kure("hava", 2.09, kenar_isigi("hava", (0.22, 0.50, 1.0), 1.5, 4.5), dilim=160)
    for o in (yerkure, bulut):
        o.rotation_euler = (0.41, 0, 0)
    isik("SUN", 5.5, karis(gunes, (1, 1, 1), 0.4), (6, -5, 3), (0, 0, 0), 0.5)

    def kare(t, u):
        yerkure.rotation_euler.z, bulut.rotation_euler.z = 0.6 + t * 0.045, 0.6 + t * 0.060
        a = -math.pi / 2 - 0.25 + 0.03 * t
        r = 14.6 - 1.8 * yumusak(u)
        kamera((r * math.cos(a), r * math.sin(a), 1.0), (0, 0, 0), 38, -0.13)
    return kare


def gezegenler(renk):
    _, _, gunes, vurgu, _ = RENKLER[renk]
    gok(renk, 1.0, 1300, duz=(0.0015, 0.0025, 0.009))
    kure("gunes", 0.80, parlak("gunes", (1.0, 0.50, 0.14), 3.2))
    isik("POINT", 2600, karis(gunes, (1, 0.9, 0.7), 0.5), (0, 0, 0), boyut=0.9, golge=False)
    halka = saydam(parlak("yorunge", (0.35, 0.50, 0.85), 0.35))
    liste = [(1.7, 0.13, (0.55, 0.42, 0.33), 0.55), (2.45, 0.22, (0.80, 0.56, 0.30), 0.40), (3.3, 0.25, (0.12, 0.36, 0.75), 0.31),
             (4.2, 0.18, (0.72, 0.25, 0.12), 0.25), (5.6, 0.55, (0.76, 0.58, 0.42), 0.15), (7.3, 0.45, (0.82, 0.70, 0.46), 0.11)]
    hepsi = []
    for i, (r, b, c, hiz) in enumerate(liste):
        m = bpy.data.materials.new("gezegen")
        d = Dugum(m.node_tree)
        yer = d.yeni("ShaderNodeMapping", {0: d.yeni("ShaderNodeTexCoord").outputs["Object"], "Scale": (0.6, 0.6, 5.0 / b * 0.3)}).outputs[0]
        n = d.yeni("ShaderNodeTexNoise", {"Vector": yer, "Scale": 1.4, "Detail": 6.0}).outputs[0]
        d.bitir(d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": d.rampa(n, [(0.3, karis(c, (0, 0, 0), 0.45)), (0.6, c), (0.75, karis(c, (1, 1, 1), 0.35))]), "Roughness": 0.8}).outputs[0])
        o = kure("gezegen", b, m, dilim=64)
        cizgi("yorunge", [(r * math.cos(a * math.pi / 8), r * math.sin(a * math.pi / 8), 0) for a in range(17)], 0.006, halka)
        if i == 5:
            h = torna("halka", [(b * 1.45, 0), (b * 2.25, 0)], malzeme("halka", (0.75, 0.64, 0.46), 0.8, isik=0.12), 128)
            h.parent, h.rotation_euler = o, (0.45, 0.15, 0)
        hepsi.append((o, r, hiz, 1.1 + i * 2.05))

    def kare(t, u):
        for o, r, hiz, a in hepsi:
            o.location = (r * math.cos(a + hiz * t), r * math.sin(a + hiz * t), 0)
            o.rotation_euler.z = t * 0.5
        a = -1.75 + 0.022 * t
        kamera((17.5 * math.cos(a), 17.5 * math.sin(a), 12 - 2 * yumusak(u)), (0, 0, 0), 31, -0.12)
    return kare


def galaksi(renk):
    _, ufuk, _, vurgu, _ = RENKLER[renk]
    gok(renk, 1.0, 1100, duz=(0.0012, 0.002, 0.008))
    z = random.Random(3)
    yer, boy, c = [], [], []
    for i in range(38000):
        cekirdek = z.random() < 0.24
        r = abs(z.gauss(0, 0.62)) if cekirdek else 0.45 + 5.2 * z.random() ** 0.75
        a = z.random() * 2 * math.pi if cekirdek else (z.randrange(2) * math.pi + 1.75 * math.log(r + 0.35) + z.gauss(0, 0.34 + 0.10 / r))
        yer.append((r * math.cos(a), r * math.sin(a), z.gauss(0, 0.20 * math.exp(-r * 0.6) + 0.035)))
        p = z.random() ** 7
        boy.append(0.007 + 0.017 * p)
        k = min(1, r / 3.6)
        c.append([x * (0.55 + 2.4 * p) for x in karis(karis(vurgu, (1, 0.9, 0.75), 0.4), karis((0.30, 0.48, 1.0), (1.0, 0.35, 0.60), z.random() ** 3), k)])
    g = parcalar("galaksi", yer, boy, parlak("galaksi", (1, 1, 1), 1.5, True), c)
    m = saydam(bpy.data.materials.new("bulutsu"))
    d = Dugum(m.node_tree)
    yer = d.yeni("ShaderNodeTexCoord").outputs["Object"]
    uz = d.yeni("ShaderNodeVectorMath", {0: yer}, operation="LENGTH").outputs["Value"]
    s = d.rampa(d.yeni("ShaderNodeMapRange", {0: uz, 1: 0.0, 2: 6.0}).outputs[0], [(0.0, (0.75,) * 3), (0.16, (0.22,) * 3), (0.65, (0.05,) * 3), (1.0, (0, 0, 0))])
    r = d.rampa(d.yeni("ShaderNodeMapRange", {0: uz, 1: 0.0, 2: 4.0}).outputs[0], [(0.0, karis(vurgu, (1, 1, 1), 0.3)), (0.4, (0.55, 0.30, 0.55)), (1.0, (0.10, 0.22, 0.70))])
    d.bitir(d.yeni("ShaderNodeMixShader", {0: s, 1: d.yeni("ShaderNodeBsdfTransparent").outputs[0], 2: d.yeni("ShaderNodeEmission", {"Color": r, "Strength": 1.1}).outputs[0]}).outputs[0])
    izgara("bulutsu", 13, 13, 2, 2, mat=m)

    def kare(t, u):
        g.rotation_euler.z = -0.045 * t
        a = -1.2 + 0.02 * t
        kamera((13 * math.cos(a), 13 * math.sin(a), 11.5 - 2.2 * yumusak(u)), (0, 0, 0), 31, -0.12)
    return kare


def gunes_diski(renk, yer, r, guc):
    """Ufukta güneş veya gecede ay."""
    c = karis(RENKLER[renk][2], (1, 1, 1), 0.35)
    o = kure("disk", r, parlak("disk", c, guc), yer)
    h = saydam(bpy.data.materials.new("hale"))
    d = Dugum(h.node_tree)
    uz = d.yeni("ShaderNodeVectorMath", {0: d.yeni("ShaderNodeTexCoord").outputs["Object"]}, operation="LENGTH").outputs["Value"]
    k = d.yeni("ShaderNodeMath", {0: d.yeni("ShaderNodeMapRange", {0: uz, 1: r * 7, 2: 0.0}).outputs[0], 1: 3.0}, operation="POWER").outputs[0]
    k = d.yeni("ShaderNodeMath", {0: k, 1: 0.55}, operation="MULTIPLY").outputs[0]
    d.bitir(d.yeni("ShaderNodeMixShader", {0: k, 1: d.yeni("ShaderNodeBsdfTransparent").outputs[0], 2: d.yeni("ShaderNodeEmission", {"Color": c, "Strength": 1.0}).outputs[0]}).outputs[0])
    n = ag("hale", [(-r * 7, 0, -r * 7), (r * 7, 0, -r * 7), (r * 7, 0, r * 7), (-r * 7, 0, r * 7)], [(0, 1, 2, 3)], h)
    n.location = (yer[0], yer[1] + r * 1.2, yer[2])
    return o, n


def deniz(renk):
    ust, ufuk, gunes, _, _ = RENKLER[renk]
    gok(renk)
    if renk == "gece":
        yildizlar(700, 900, True)
    m = sisli("su", lambda d: karis(ust, (0.0, 0.05, 0.09), 0.65), ufuk, 60, 420, 0.10)
    o = izgara("deniz", 1, 1, 2, 2, mat=m)
    k = o.modifiers.new("dalga", "OCEAN")
    k.geometry_mode, k.repeat_x, k.repeat_y, k.resolution, k.viewport_resolution = "GENERATE", 5, 8, 10, 10
    k.spatial_size, k.size, k.wave_scale, k.wind_velocity, k.choppiness, k.wave_alignment, k.random_seed = 50, 1.0, 1.5, 11, 1.1, 0.25, 4
    o.location = (-100, 0, 0)
    disk, hale = gunes_diski(renk, (0, 560, 62), 24, 3.0 if renk != "gece" else 1.8)
    isik("SUN", 0.8, gunes, (0, 560, 110), (0, 0, 0), 3)

    def kare(t, u):
        k.time = 2.0 + t * 0.85
        disk.location.z = hale.location.z = 62 + 14 * u
        kamera((0, 4 + t * 0.55, 4.6 + 0.15 * math.sin(t * 0.7)), (0, 200, 14), 34, -0.10)
    return kare


def daglar(renk):
    ust, ufuk, gunes, _, _ = RENKLER[renk]
    gok(renk)
    if renk == "gece":
        yildizlar(900, 900, True)

    def yuksek(x, y):
        v = Vector((x * 0.013 + 4.3, y * 0.013 + 1.7, 0.2))
        h = noise.ridged_multi_fractal(v, 0.95, 2.1, 7, 1.0, 2.0)
        orta = min(1.0, abs(x) / 75) ** 1.4
        return h * 34 * (0.14 + 0.86 * orta) * min(1.0, 0.35 + max(0, y + 160) / 260) - 16

    def renk_ver(d):
        g = d.yeni("ShaderNodeNewGeometry")
        egim = d.yeni("ShaderNodeSeparateXYZ", {0: g.outputs["Normal"]}).outputs[2]
        z = d.yeni("ShaderNodeSeparateXYZ", {0: g.outputs["Position"]}).outputs[2]
        n = d.yeni("ShaderNodeTexNoise", {"Vector": g.outputs["Position"], "Scale": 0.12, "Detail": 8.0}).outputs[0]
        kaya = d.rampa(n, [(0.35, (0.05, 0.06, 0.055)), (0.65, (0.15, 0.14, 0.12))])
        ot = d.rampa(n, [(0.35, (0.025, 0.06, 0.025)), (0.65, (0.07, 0.11, 0.04))])
        yer = d.yeni("ShaderNodeMix", {0: d.rampa(egim, [(0.62, (0, 0, 0)), (0.80, (1, 1, 1))]), 6: kaya, 7: ot}, data_type="RGBA").outputs[2]
        ustu = d.yeni("ShaderNodeMath", {0: d.rampa(d.yeni("ShaderNodeMapRange", {0: z, 1: 10.0, 2: 40.0}).outputs[0], [(0.2, (0, 0, 0)), (0.6, (1, 1, 1))]), 1: d.rampa(egim, [(0.45, (0, 0, 0)), (0.62, (1, 1, 1))])}, operation="MULTIPLY").outputs[0]
        return d.yeni("ShaderNodeMix", {0: ustu, 6: yer, 7: (0.86, 0.89, 0.95, 1)}, data_type="RGBA").outputs[2]
    izgara("arazi", 420, 460, 330, 360, yuksek, sisli("arazi", renk_ver, karis(ufuk, ust, 0.35), 70, 760))
    disk, hale = gunes_diski(renk, (0, 520, 46), 18, 3.0 if renk != "gece" else 1.8)
    isik("SUN", 6.5, gunes, (-150, 120, 90), (0, 0, 0), 1)
    isik("SUN", 0.8, karis(ust, (1, 1, 1), 0.3), (40, -200, 160), (0, 0, 0), 20, False)

    def kare(t, u):
        disk.location.z = hale.location.z = 40 + 30 * yumusak(u)
        kamera((-3 + 6 * u, -205 + 1.6 * t, 17 + 2.5 * u), (0, 160, 16), 33, -0.10)
    return kare


def toprak(renk_a=(0.045, 0.024, 0.012), renk_b=(0.16, 0.085, 0.045)):
    m = bpy.data.materials.new("toprak")
    d = Dugum(m.node_tree)
    yer = d.yeni("ShaderNodeTexCoord").outputs["Object"]
    n = d.yeni("ShaderNodeTexNoise", {"Vector": yer, "Scale": 7.0, "Detail": 12.0, "Roughness": 0.68}).outputs[0]
    b = d.yeni("ShaderNodeBump", {"Height": n, "Strength": 0.9, "Distance": 0.10}).outputs[0]
    d.bitir(d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": d.rampa(n, [(0.35, renk_a), (0.65, renk_b)]), "Roughness": 0.95, "Normal": b}).outputs[0])
    return m


def yaprak_agi(ad, mat, boy=1.0, en=0.42, kivrim=0.25):
    n, f, adim = [], [], 14
    for i in range(adim + 1):
        s = i / adim
        g = en * math.sin(math.pi * s ** 0.75) ** 0.9 + 0.004
        for k in range(-3, 4):
            y = k / 3
            n.append((s * boy, y * g * boy, boy * (0.10 * abs(y) * math.sin(math.pi * s) - kivrim * s * s + 0.22 * s)))
    for i in range(adim):
        for k in range(6):
            f.append((i * 7 + k, i * 7 + k + 1, (i + 1) * 7 + k + 1, (i + 1) * 7 + k))
    return ag(ad, n, f, mat)


def yaprak_malzeme(c=(0.10, 0.36, 0.05)):
    m = bpy.data.materials.new("yaprak")
    d = Dugum(m.node_tree)
    a = d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": tuple(c), "Roughness": 0.45}).outputs[0]
    b = d.yeni("ShaderNodeBsdfTranslucent", {"Color": karis(c, (0.65, 0.85, 0.10), 0.5)}).outputs[0]
    d.bitir(d.yeni("ShaderNodeMixShader", {0: 0.45, 1: a, 2: b}).outputs[0])
    return m


def zerreler(sayi, kutu, boy, renk, guc, tohum=5):
    z = random.Random(tohum)
    yer = [[z.uniform(a, b) for a, b in kutu] for _ in range(sayi)]
    return parcalar("zerreler", yer, [boy * (0.4 + z.random()) for _ in yer], parlak("zerre", renk, guc))


def tohum(renk):
    ust, ufuk, gunes, vurgu, _ = RENKLER[renk]
    gok(renk, 0.55)
    izgara("yer", 40, 60, 260, 300, lambda x, y: 0.30 * math.exp(-(x * x + y * y) / 1.6) + 0.10 * noise.fractal(Vector((x * 0.9, y * 0.9, 0)), 1.0, 2.0, 5) + 0.02 * noise.noise(Vector((x * 6, y * 6, 1))), sisle(toprak(), [c * 0.55 for c in ufuk], 8, 30))
    yesil = malzeme("sap", (0.16, 0.38, 0.07), 0.5)
    sap = cizgi("sap", [(0, 0, 0.1), (0.05, 0.02, 0.6), (-0.04, 0.0, 1.15), (0.02, 0.0, 1.75)], 0.026, yesil, lambda s: 1.2 - 0.5 * s)
    yap = yaprak_malzeme()
    yapraklar = [(yaprak_agi("yaprak", yap, b), z, a, egim, bas) for b, z, a, egim, bas in
                 [(0.80, 1.73, 0.25, 0.45, 0.20), (0.80, 1.73, 0.25 + math.pi, 0.45, 0.23), (0.50, 1.20, 0.9, 0.35, 0.38), (0.46, 0.92, 3.7, 0.35, 0.44)]]
    bpy.context.view_layer.update()
    uc = sap.data.splines[0].bezier_points
    yol = [q for i in range(len(uc) - 1) for q in interpolate_bezier(uc[i].co, uc[i].handle_right, uc[i + 1].handle_left, uc[i + 1].co, 33)[:32]] + [uc[-1].co.copy()]
    z = zerreler(170, [(-2.2, 2.2), (-1.5, 3.0), (0.2, 4.2)], 0.010, vurgu, 6)
    isik("SUN", 4.5, gunes, (-5, 7, 6), (0, 0, 0.8), 2)
    isik("AREA", 160, karis(gunes, (1, 1, 1), 0.5), (3.5, -4, 4), (0, 0, 0.8), 3, False)

    def kare(t, u):
        b = yumusak(0.16 + u * 2.0)
        boy = 0.06 + 0.94 * b
        sap.data.bevel_factor_end = boy
        tepe = yol[round(boy * (len(yol) - 1))]  # tepe yaprakları uzayan sapın ucuyla birlikte yükselir
        for o, yer, a, egim, bas in yapraklar:
            g = yumusak((u - bas) / 0.30)
            o.scale = (max(g, 0.001),) * 3
            o.location = (tepe.x, tepe.y, tepe.z - 0.03) if yer > 1.5 else (0.0, 0, yer - 0.03)
            o.rotation_euler = (0.05 * math.sin(t * 1.3 + a), -egim - 0.7 * (1 - g) + 0.04 * math.sin(t * 1.7 + a * 2), a)
        z.location.z = 0.06 * t
        z.rotation_euler.z = 0.01 * t
        a = -math.pi / 2 - 0.22 + 0.030 * t
        kamera((6.9 * math.cos(a), 6.9 * math.sin(a), 1.75), (0, 0, 1.25), 45, -0.12, 6.8, 1.2)
    return kare


def agac(renk):
    ust, ufuk, gunes, vurgu, _ = RENKLER[renk]
    gok(renk)
    if renk == "gece":
        yildizlar(700, 400, True)

    def ot(d):
        n = d.yeni("ShaderNodeTexNoise", {"Vector": d.yeni("ShaderNodeTexCoord").outputs["Object"], "Scale": 1.8, "Detail": 10.0}).outputs[0]
        return d.rampa(n, [(0.3, (0.03, 0.07, 0.015)), (0.7, (0.12, 0.19, 0.04))])
    tepe = lambda x, y: 2.4 * math.exp(-(x * x + y * y) / 160) - 2.4 + 0.8 * noise.fractal(Vector((x * 0.05, y * 0.05, 3)), 1.0, 2.0, 4)
    izgara("cimen", 260, 260, 200, 200, tepe, sisli("cimen", ot, ufuk, 25, 130))
    z = random.Random(11)
    n, f, uclar = [], [], []

    def dal(p, yon, boy, r, derece):
        adim, onceki = 5, None
        for i in range(adim + 1):
            q = r * (1 - 0.42 * i / adim)
            e1 = yon.orthogonal().normalized()
            e2 = yon.cross(e1)
            bas = len(n)
            n.extend(tuple(p + (e1 * math.cos(k * math.pi / 4) + e2 * math.sin(k * math.pi / 4)) * q) for k in range(8))
            if onceki is not None:
                f.extend((onceki + k, onceki + (k + 1) % 8, bas + (k + 1) % 8, bas + k) for k in range(8))
            onceki = bas
            if derece >= 4:
                uclar.append(p.copy())
            if i < adim:
                yon = (yon + Vector((z.gauss(0, 0.10), z.gauss(0, 0.10), 0.05))).normalized()
                p = p + yon * boy / adim
        if derece < 6:
            for k in range(3 if derece < 3 else 2):
                a = z.uniform(0, 2 * math.pi) if derece else k * 2.1 + 0.3
                yan = (yon.orthogonal().normalized() @ Matrix.Rotation(a, 3, yon)).normalized()
                dal(p, (yon + yan * z.uniform(0.55, 0.95)).normalized(), boy * z.uniform(0.66, 0.80), r * 0.58, derece + 1)
    taban = tepe(0, 0)
    dal(Vector((0, 0, taban - 0.3)), Vector((0.03, 0, 1)), 2.7, 0.36, 0)
    kabuk = malzeme("kabuk", (0.10, 0.062, 0.038), 0.95)
    ag("agac", n, f, kabuk)
    ln, lf = [], []
    for p in uclar:
        for _ in range(7):
            c = p + Vector((z.gauss(0, 0.20), z.gauss(0, 0.20), z.gauss(0, 0.17)))
            a = Vector((z.gauss(0, 1), z.gauss(0, 1), z.gauss(0, 1))).normalized()
            b = a.orthogonal().normalized()
            s = z.uniform(0.07, 0.13)
            k = len(ln)
            ln.extend([tuple(c - a * s), tuple(c + b * s * 0.55), tuple(c + a * s), tuple(c - b * s * 0.55)])
            lf.append((k, k + 1, k + 2, k + 3))
    yapraklar = ag("yapraklar", ln, lf, yaprak_malzeme((0.13, 0.30, 0.045)), False)
    esas = np.array(ln)
    faz = np.repeat(np.random.default_rng(2).uniform(0, 6.28, len(ln) // 4), 4)
    uc = zerreler(90, [(-5, 5), (-4, 6), (-1.0, 6)], 0.022, vurgu, 3)
    disk, hale = gunes_diski(renk, (-14, 230, 40), 11, 4.0 if renk != "gece" else 2.0)
    isik("SUN", 4.5, gunes, (-8, 14, 10), (0, 0, 2), 1.5)
    isik("SUN", 1.3, karis(ust, (1, 1, 1), 0.55), (6, -12, 7), (0, 0, 2), 25, False)

    def kare(t, u):
        p = esas.copy()
        s = 0.030 * np.sin(1.6 * t + faz) + 0.022 * np.sin(0.9 * t + esas[:, 0])
        p[:, 0] += s
        p[:, 2] += 0.5 * s
        yapraklar.data.vertices.foreach_set("co", p.ravel())
        yapraklar.data.update()
        uc.location = (0.12 * t, 0, 0.05 * t)
        a = -math.pi / 2 + 0.18 - 0.026 * t
        r = 30 - 3 * yumusak(u)
        kamera((r * math.cos(a), r * math.sin(a), 2.0), (0, 0, taban + 4.1), 42, -0.13)
    return kare


def yagmur(renk):
    ust, ufuk, gunes, _, _ = RENKLER[renk]
    gok(renk, 1.6 if renk == "gece" else 0.75)
    m = bpy.data.materials.new("su")
    d = Dugum(m.node_tree)
    d.bitir(d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": karis(ust, (0.01, 0.03, 0.04), 0.7), "Roughness": 0.12, "Metallic": 0.6}).outputs[0])
    nx, ny = 260, 330
    su = izgara("su", 9, 15, nx, ny, mat=m)
    k = np.array([v.co[:] for v in su.data.vertices])
    z = random.Random(9)
    damlalar = [(z.uniform(-3.2, 3.2), z.uniform(-5.5, 6.0), z.uniform(-3, 40)) for _ in range(330)]
    dm = saydam(bpy.data.materials.new("damla"))
    d = Dugum(dm.node_tree)
    d.bitir(d.yeni("ShaderNodeMixShader", {0: 0.42, 1: d.yeni("ShaderNodeBsdfTransparent").outputs[0], 2: d.yeni("ShaderNodeEmission", {"Color": karis(ufuk, (1, 1, 1), 0.6), "Strength": 1.0}).outputs[0]}).outputs[0])
    seritler = []
    for _ in range(260):
        o = (z.uniform(-4, 4), z.uniform(-5, 9), z.uniform(0, 9))
        seritler.append(o)
    sn, sf = [], []
    for i, _ in enumerate(seritler):
        sn.extend([(-0.005, 0, 0), (0.005, 0, 0), (0.002, 0, 0.42), (-0.002, 0, 0.42)])
        sf.append((i * 4, i * 4 + 1, i * 4 + 2, i * 4 + 3))
    serit = ag("serit", sn, sf, dm, False)
    s0, sy = np.array(sn), np.repeat(np.array(seritler), 4, axis=0)
    isik("SUN", 1.4, karis(gunes, (1, 1, 1), 0.4), (-5, 9, 6), (0, 0, 0), 25)

    def kare(t, u):
        h = 0.012 * np.sin(k[:, 0] * 2.1 + t * 1.1) + 0.010 * np.sin(k[:, 1] * 2.7 - t * 1.4)
        for x, y, bas in damlalar:
            yas = t - bas
            if not 0 < yas < 2.6:
                continue
            r = np.hypot(k[:, 0] - x, k[:, 1] - y)
            on = yas * 0.62
            h += 0.10 * math.exp(-1.2 * yas) * np.exp(-((r - on) / 0.13) ** 2) * np.cos((r - on) * 30)
        p = k.copy()
        p[:, 2] = h
        su.data.vertices.foreach_set("co", p.ravel())
        su.data.update()
        q = s0 + sy
        q[:, 2] = s0[:, 2] + (sy[:, 2] - t * 7.5) % 9.0
        serit.data.vertices.foreach_set("co", q.ravel())
        serit.data.update()
        kamera((0.25 * math.sin(t * 0.2), -6.6 + 0.10 * t, 2.7), (0, 0.6, 0.15), 40, -0.06, 6.6, 2.0)
    return kare


def kemer_agi(ad, ic, yan, ayak, derin, dis_en, dis_ust, mat):
    """Sivri kemerli duvar parçası."""
    ust = []
    r = ic * 1.45
    son = math.acos((r - ic) / r)
    for i in range(13):
        a = son * i / 12
        ust.append((ic - r + r * math.cos(a), ayak + r * math.sin(a)))
    yol = [(ic, 0)] + ust
    yol = yol + [(-x, y) for x, y in reversed(yol[:-1])]
    cerceve = []
    for x, y in yol:
        cerceve.append((dis_en if x > 1e-3 else -dis_en if x < -1e-3 else 0, min(dis_ust, y if y < ayak else ayak + (y - ayak) * (dis_ust - ayak) / (ust[-1][1] - ayak))))
    n, f, s = [], [], len(yol)
    for d in (0, derin):
        n += [(x, d, y) for x, y in yol] + [(x, d, y) for x, y in cerceve]
    for i in range(s - 1):
        f.append((i, i + 1, s + i + 1, s + i))
        f.append((2 * s + i + 1, 2 * s + i, 3 * s + i, 3 * s + i + 1))
        f.append((i + 1, i, 2 * s + i, 2 * s + i + 1))
    o = ag(ad, n, f, mat, False)
    # Köşelerdeki boşluk üst şeritle kapanır.
    ag(ad + "ust", [(-dis_en, 0, dis_ust), (dis_en, 0, dis_ust), (dis_en, 0, dis_ust + 6), (-dis_en, 0, dis_ust + 6)], [(0, 1, 2, 3)], mat, False).parent = o
    return o


def tas(ad, a, b, puruz=0.75):
    m = bpy.data.materials.new(ad)
    d = Dugum(m.node_tree)
    yer = d.yeni("ShaderNodeNewGeometry").outputs["Position"]
    n = d.yeni("ShaderNodeTexNoise", {"Vector": yer, "Scale": 1.6, "Detail": 10.0, "Roughness": 0.62}).outputs[0]
    t = d.yeni("ShaderNodeBump", {"Height": n, "Strength": 0.25, "Distance": 0.05}).outputs[0]
    d.bitir(d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": d.rampa(n, [(0.3, a), (0.7, b)]), "Roughness": puruz, "Normal": t}).outputs[0])
    return m


def kemerler(renk):
    ust, ufuk, gunes, vurgu, _ = RENKLER[renk]
    gok(renk, 0.35, duz=karis(ust, ufuk, 0.35))
    duvar = tas("tas", (0.40, 0.31, 0.22), (0.68, 0.56, 0.42))
    for i in range(9):
        kemer_agi("kemer", 1.55, 0, 2.5, 0.75, 4.2, 6.2, duvar).location = (0, i * 3.4, 0)
    zemin = izgara("zemin", 12, 60, 2, 2, mat=tas("mermer", (0.30, 0.25, 0.20), (0.50, 0.43, 0.35), 0.16))
    zemin.location = (0, 20, 0)
    kapi = ag("isik", [(-9, 33, -1), (9, 33, -1), (9, 33, 13), (-9, 33, 13)], [(0, 1, 2, 3)], parlak("kapi", karis(vurgu, (1, 0.96, 0.86), 0.45), 2.6), False)
    isik("AREA", 2200, vurgu, (0, 31, 3.4), (0, 0, 1.8), 4)
    for i in range(8):
        for y in (-1, 1):
            isik("AREA", 55, karis(gunes, (1, 1, 1), 0.2), (y * 3.6, i * 3.4 + 2.1, 4.0), (0, i * 3.4 + 2.1, 0.5), 0.9)
    z = zerreler(380, [(-1.8, 1.8), (3.5, 26), (0.1, 4.2)], 0.008, vurgu, 5)

    def kare(t, u):
        z.location = (0.05 * math.sin(t * 0.4), 0, 0.03 * t)
        kamera((0.10 * math.sin(t * 0.25), -7.5 + 0.55 * t, 1.75), (0, 30, 2.35), 36, -0.06)
    return kare


def kandil(renk):
    ust, ufuk, gunes, vurgu, _ = RENKLER[renk]
    koyu = karis(ust, (0.012, 0.014, 0.03), 0.75)
    gok(renk, 0.5, duz=koyu)
    kemer = kemer_agi("nis", 2.3, 0, 2.0, 0.5, 9, 7.5, tas("duvar", (0.20, 0.20, 0.24), (0.36, 0.34, 0.36)))
    kemer.location = (0, 2.2, -1.6)
    arka = izgara("arka", 20, 20, 2, 2, mat=tas("arka", (0.06, 0.08, 0.13), (0.12, 0.14, 0.20)))
    arka.location, arka.rotation_euler = (0, 3.6, 3), (math.pi / 2, 0, 0)
    pirinc = malzeme("pirinc", (0.80, 0.52, 0.20), 0.28, 1.0)
    asili = koy(bpy.data.objects.new("asili", None))
    asili.location = (0, 0, 6.0)
    cam = kenar_isigi("cam", karis(vurgu, (1, 0.85, 0.6), 0.4), 0.9, 1.9)
    govde = torna("cam", yumusat([(0.20, -0.62), (0.34, -0.56), (0.55, -0.34), (0.60, -0.10), (0.50, 0.14), (0.34, 0.30), (0.33, 0.40), (0.52, 0.72)]), cam)
    parca = [govde, torna("dip", [(0.001, -0.78), (0.16, -0.76), (0.12, -0.68), (0.21, -0.62), (0.22, -0.56), (0.16, -0.55)], pirinc),
             torna("bilezik", [(0.335, 0.27), (0.375, 0.30), (0.375, 0.38), (0.335, 0.41)], pirinc), torna("agiz", [(0.51, 0.70), (0.545, 0.72), (0.53, 0.75), (0.50, 0.73)], pirinc),
             torna("tepe", [(0.001, 2.32), (0.14, 2.28), (0.20, 2.20), (0.03, 2.12)], pirinc), kure("fitil", 0.05, pirinc, (0, 0, -0.36))]
    for i in range(3):
        a = i * 2 * math.pi / 3 + 0.5
        parca.append(cizgi("zincir", [(0.36 * math.cos(a), 0.36 * math.sin(a), 0.36), (0.40 * math.cos(a), 0.40 * math.sin(a), 1.2), (0.05 * math.cos(a), 0.05 * math.sin(a), 2.2)], 0.013, pirinc))
    parca.append(cizgi("ip", [(0, 0, 2.25), (0, 0, 4.0), (0, 0, 7.0)], 0.016, pirinc))
    alev = torna("alev", yumusat([(0.001, -0.32), (0.055, -0.26), (0.085, -0.16), (0.065, -0.02), (0.028, 0.10), (0.001, 0.18)]), parlak("alev", (1.0, 0.55, 0.18), 9))
    l = isik("POINT", 260, karis(vurgu, (1, 0.7, 0.4), 0.4), (0, 0, -0.10), boyut=0.12)
    for o in parca + [alev, l]:
        o.location.z -= 4.2
        o.parent = asili
    z = zerreler(170, [(-2.0, 2.0), (-1.0, 2.0), (-0.6, 4.0)], 0.007, vurgu, 4)
    isik("AREA", 110, karis(ust, (0.6, 0.75, 1), 0.6), (-4, -5, 6), (0, 1, 2), 4)
    isik("AREA", 45, vurgu, (3, -3, 3), (0, 0, 1.8), 2)

    def kare(t, u):
        asili.rotation_euler = (0.018 * math.sin(t * 1.25 + 1), 0.040 * math.sin(t * 1.25), 0.10 * math.sin(t * 0.3))
        t1 = 0.5 * math.sin(t * 9.1) + 0.3 * math.sin(t * 14.7 + 1) + 0.2 * math.sin(t * 23.3 + 2)
        g = yumusak(t / 2.2)
        alev.scale = (g * (1 + 0.05 * t1) + 0.001, g * (1 + 0.05 * t1) + 0.001, g * (1 + 0.13 * t1) + 0.001)
        l.data.energy = 260 * g * (1 + 0.09 * t1)
        z.location.z = 0.035 * t
        kamera((0.5 * math.sin(t * 0.12 - 0.5), -9.6 + 1.0 * yumusak(u), 1.6), (0, 0, 2.0), 42, -0.09)
    return kare


def kitap(renk):
    ust, ufuk, gunes, vurgu, _ = RENKLER[renk]
    gok(renk, 0.35, duz=karis(ust, (0.02, 0.015, 0.02), 0.6))
    m = bpy.data.materials.new("ahsap")
    d = Dugum(m.node_tree)
    yer = d.yeni("ShaderNodeMapping", {0: d.yeni("ShaderNodeTexCoord").outputs["Object"], "Scale": (0.35, 5.0, 1.0)}).outputs[0]
    n = d.yeni("ShaderNodeTexNoise", {"Vector": yer, "Scale": 2.2, "Detail": 9.0, "Distortion": 0.6}).outputs[0]
    d.bitir(d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": d.rampa(n, [(0.32, (0.045, 0.02, 0.01)), (0.68, (0.19, 0.095, 0.045))]), "Roughness": 0.42}).outputs[0])
    izgara("masa", 30, 30, 2, 2, mat=m)
    kagit, deri, yaldiz = malzeme("kagit", (0.82, 0.74, 0.58), 0.85), malzeme("deri", (0.13, 0.03, 0.022), 0.5), malzeme("yaldiz", (0.85, 0.58, 0.22), 0.3, 1.0)
    en, boy, kat = 1.55, 2.3, 26

    def sayfa(kalkik):
        return lambda s: 0.10 + 0.30 * math.sin(min(1, s * 1.25) * math.pi) ** 0.8 * (1 - s * 0.55) * kalkik

    def yaprak(yan, kalkik, mat, ad, alt=False):
        g, n, f = sayfa(kalkik), [], []
        for i in range(kat + 1):
            s = i / kat
            for y in (-boy / 2, boy / 2):
                n += [(yan * s * en, y, g(s) if not alt else 0.05)]
        for i in range(kat):
            f.append((2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2))
        return ag(ad, n, f, mat)
    for yan in (-1, 1):
        yaprak(yan, 1.0, kagit, "sayfa")
        # Sayfa kalınlığı ve kapak
        n, f, g = [], [], sayfa(1.0)
        for y in (-boy / 2, boy / 2):
            b = len(n)
            for i in range(kat + 1):
                n += [(yan * i / kat * en, y, g(i / kat)), (yan * i / kat * en, y, 0.05)]
            f += [(b + 2 * i, b + 2 * i + 1, b + 2 * i + 3, b + 2 * i + 2) for i in range(kat)]
        n += [(yan * en, -boy / 2, g(1)), (yan * en, boy / 2, g(1)), (yan * en, boy / 2, 0.05), (yan * en, -boy / 2, 0.05)]
        f.append(tuple(range(len(n) - 4, len(n))))
        ag("kenar", n, f, malzeme("kenar", (0.62, 0.52, 0.36), 0.9), False)
        # Sayfalar boştur; yalnız ince yaldız çerçeve vardır, yazı taklidi yapılmaz.
        for a, b2 in ((0.13, 0.90),):
            nok = [(a, -0.42), (b2, -0.42), (b2, 0.42), (a, 0.42), (a, -0.42)]
            for (x1, y1), (x2, y2) in zip(nok, nok[1:]):
                yol = [(yan * (x1 + (x2 - x1) * k / 10) * en, (y1 + (y2 - y1) * k / 10) * boy, g(x1 + (x2 - x1) * k / 10) + 0.004) for k in range(11)]
                cizgi("cerceve", yol, 0.006, yaldiz)
        ag("kapak", [(0, -boy / 2 - 0.07, 0.03), (yan * (en + 0.08), -boy / 2 - 0.07, 0.03), (yan * (en + 0.08), boy / 2 + 0.07, 0.03), (0, boy / 2 + 0.07, 0.03)], [(0, 1, 2, 3)], deri, False)
    donen_n, donen_f = [], []
    for i in range(kat + 1):
        donen_n += [(0, -boy / 2, 0), (0, boy / 2, 0)]
    donen_f = [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(kat)]
    donen = ag("donen", donen_n, donen_f, kagit)
    z = random.Random(5)
    izler = [(z.uniform(-1.1, 1.1), z.uniform(-0.9, 0.9), z.uniform(0, 1), z.uniform(0.6, 1.4), z.uniform(0, 6.28)) for _ in range(260)]
    zerre = parcalar("zerre", [(0, 0, 0)] * len(izler), [0.006 + 0.012 * z.random() ** 3 for _ in izler], parlak("zerre", vurgu, 9))
    zk = np.array([v.co[:] for v in zerre.data.vertices])
    iz = np.repeat(np.array(izler), 4, axis=0)
    l = isik("POINT", 26, vurgu, (0, 0, 0.95), boyut=0.35, golge=False)
    isik("AREA", 130, karis(gunes, (1, 0.9, 0.75), 0.4), (-3.5, 3.0, 4.0), (0, 0, 0), 1.6)

    def kare(t, u):
        # Orta yaprak bir kez döner.
        q = yumusak((u - 0.18) / 0.5)
        g, p = sayfa(1.0), []
        for i in range(kat + 1):
            s = i / kat
            a = math.pi * q + 0.55 * math.sin(math.pi * q) * (s - 0.5)
            x, h = s * en * math.cos(a), 0.10 + s * en * math.sin(a) + (g(s) - 0.10 + 0.006) * abs(math.cos(a)) ** 2
            p += [(x, -boy / 2, h), (x, boy / 2, h)]
        donen.data.vertices.foreach_set("co", np.array(p).ravel())
        donen.data.update()
        o = (iz[:, 2] + t * 0.085 * iz[:, 3]) % 1.0
        yay = 0.45 + 0.75 * o
        k = zk.copy() * np.sin(np.pi * o)[:, None]
        k[:, 0] += iz[:, 0] * yay + 0.12 * np.sin(t * 0.7 + iz[:, 4])
        k[:, 1] += iz[:, 1] * yay + 0.10 * np.cos(t * 0.6 + iz[:, 4])
        k[:, 2] += 0.35 + 2.9 * o
        zerre.data.vertices.foreach_set("co", k.ravel())
        zerre.data.update()
        l.data.energy = 26 + 5 * math.sin(t * 1.1)
        a = -math.pi / 2 - 0.30 + 0.035 * t
        kamera((8.0 * math.cos(a), 8.0 * math.sin(a), 5.6 - 0.5 * yumusak(u)), (0, 0, 0.65), 42, -0.10, 9.4, 2.4)
    return kare


def kumsaati(renk):
    ust, ufuk, gunes, vurgu, _ = RENKLER[renk]
    gok(renk, 0.55)
    izgara("yer", 120, 120, 2, 2, mat=sisle(tas("yer", (0.10, 0.075, 0.055), (0.20, 0.15, 0.11), 0.30), [c * 0.55 for c in ufuk], 11, 45))
    ahsap = malzeme("ahsap", (0.17, 0.072, 0.030), 0.38)
    for z in (0.0, 3.42):
        torna("taban", [(0.001, z), (1.12, z), (1.20, z + 0.05), (1.20, z + 0.15), (1.12, z + 0.20), (0.001, z + 0.20)], ahsap)
    for i in range(3):
        a = i * 2 * math.pi / 3 + 1.75
        torna("direk", [(0.055, 0.2), (0.09, 0.5), (0.05, 0.9), (0.075, 1.81), (0.05, 2.7), (0.09, 3.1), (0.055, 3.42)], ahsap, 24).location = (1.02 * math.cos(a), 1.02 * math.sin(a), 0)

    def cap(z):
        """z: boyundan uzaklık, 0-1.6"""
        return 0.045 + 0.80 * yumusak(z / 1.05) ** 0.8 - 0.10 * yumusak((z - 1.05) / 0.55)
    orta = 1.81
    zler = [i * 1.6 / 30 for i in range(31)]
    torna("cam", [(cap(z), orta - z) for z in reversed(zler)] + [(cap(z), orta + z) for z in zler[1:]], kenar_isigi("cam", karis(ufuk, (0.85, 0.93, 1.0), 0.7), 0.9, 2.2))
    m = bpy.data.materials.new("kum")
    d = Dugum(m.node_tree)
    n = d.yeni("ShaderNodeTexNoise", {"Vector": d.yeni("ShaderNodeTexCoord").outputs["Object"], "Scale": 60.0, "Detail": 3.0}).outputs[0]
    c = karis(vurgu, (0.85, 0.58, 0.28), 0.6)
    d.bitir(d.yeni("ShaderNodeBsdfPrincipled", {"Base Color": d.rampa(n, [(0.35, karis(c, (0, 0, 0), 0.35)), (0.65, c)]), "Roughness": 0.9, "Emission Color": c, "Emission Strength": 0.10}).outputs[0])
    adim, dilim = 24, 64
    bos = [(0.001, 0)] * (adim + 2)
    ustkum, altkum = torna("ustkum", bos, m, dilim), torna("altkum", bos, m, dilim)
    akis = torna("akis", [(0.018, 0), (0.014, 1)], m, 12)
    aci = [(math.cos(2 * math.pi * k / dilim), math.sin(2 * math.pi * k / dilim)) for k in range(dilim)]

    def yaz(o, profil):
        o.data.vertices.foreach_set("co", [v for r, z in profil for cx, sx in aci for v in (r * cx, r * sx, z)])
        o.data.update()
    isik("SUN", 3.5, gunes, (-5, 6, 5), (0, 0, 1.8), 2)
    isik("AREA", 330, karis(gunes, (1, 1, 1), 0.4), (4, -4, 5), (0, 0, 1.7), 3, False)
    isik("AREA", 140, vurgu, (-4, 2, 2.5), (0, 0, 1.8), 2, False)
    toz = zerreler(120, [(-2.5, 2.5), (-1, 3), (0.3, 4.6)], 0.008, vurgu, 4)

    def kare(t, u):
        h = 1.22 - 0.62 * u
        profil = [(cap(h * i / adim) * 0.965, orta + h * i / adim) for i in range(adim + 1)]
        yaz(ustkum, profil + [(0.001, orta + h - 0.30 * cap(h))])
        r = 0.42 + 0.33 * u
        dip, y = orta - 1.58, 0.16 + 0.62 * u
        alt = []
        for i in range(adim + 1):
            s = i / adim
            zz = dip + y * s
            alt.append((min(cap(orta - zz) * 0.965, max(0.001, (r + 0.35) * (1 - s) ** 0.9)), zz))
        yaz(altkum, alt + [(0.001, dip + y)])
        akis.location.z, akis.scale.z = dip + y - 0.03, orta - (dip + y) + 0.05
        toz.location.z = 0.04 * t
        a = -math.pi / 2 + 0.25 - 0.035 * t
        kamera((10.6 * math.cos(a), 10.6 * math.sin(a), 2.9), (0, 0, 1.75), 42, -0.10, 10.4, 1.4)
    return kare


SAHNELER = {f.__name__: f for f in (dunya, gezegenler, galaksi, deniz, daglar, tohum, agac, yagmur, kemerler, kandil, kitap, kumsaati)}


# ---- Çizim ----

# Yansıması görünen sahneler; diğerlerinde ışın izleme kapalıdır, çizim belirgin hızlanır.
YANSIMALI = {"yagmur", "kemerler"}
# Gölge en pahalı hesaptır; yalnız gölgesi görünen sahnelerde ve katı nesnelerde açıktır.
GOLGELI = {"daglar", "tohum", "agac", "kitap", "kumsaati"}
GOLGESIZ_AD = ("zerre", "yildiz", "cam", "hale", "hava", "bulut", "disk", "serit", "akis")


def hazirla(sahne, en, boy, fps, ornek):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.world = bpy.data.worlds.new("gok")
    r = s.render
    r.engine = "BLENDER_EEVEE"
    r.resolution_x, r.resolution_y, r.resolution_percentage, r.fps = en, boy, 100, fps
    r.image_settings.file_format, r.image_settings.quality = "JPEG", 95
    r.use_file_extension = False
    s.eevee.taa_render_samples = ornek
    s.eevee.use_raytracing = sahne in YANSIMALI
    s.eevee.use_shadows = sahne in GOLGELI
    s.eevee.shadow_resolution_scale = 0.5
    r.use_persistent_data = True
    s.view_settings.view_transform = "AgX"
    s.view_settings.look = "AgX - Medium High Contrast"
    # Işık taşması
    a = bpy.data.node_groups.new("isilti", "CompositorNodeTree")
    s.compositing_node_group = a
    a.interface.new_socket("Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    k, g, c = a.nodes.new("CompositorNodeRLayers"), a.nodes.new("CompositorNodeGlare"), a.nodes.new("NodeGroupOutput")
    g.inputs["Type"].default_value = "Bloom"
    g.inputs["Threshold"].default_value, g.inputs["Strength"].default_value, g.inputs["Size"].default_value = 1.2, 0.40, 0.5
    a.links.new(k.outputs["Image"], g.inputs["Image"])
    a.links.new(g.outputs["Image"], c.inputs[0])
    return s


def ciz(is_, sira, toplam):
    s = hazirla(is_["sahne"], is_["en"], is_["boy"], is_["fps"], is_.get("ornek", 12))
    kare = SAHNELER[is_["sahne"]](is_["renk"])
    for o in bpy.data.objects:
        if o.type in ("MESH", "CURVE") and o.name.startswith(GOLGESIZ_AD):
            o.visible_shadow = False
    adet = max(1, round(is_["sure"] * is_["fps"]))
    os.makedirs(is_["klasor"], exist_ok=True)

    def ayarla(n):
        kare(n / is_["fps"], n / max(1, adet - 1))
        bpy.context.view_layer.update()
    if is_.get("kare") is not None:
        ayarla(round((adet - 1) * is_["kare"]))
        s.render.filepath = os.path.join(is_["klasor"], "kare.jpg")
        bpy.ops.render.render(write_still=True)
        print(f"KARE {sira} {toplam} 1 1", flush=True)
        return
    for n in range(adet):
        yol = os.path.join(is_["klasor"], f"{n:05d}.jpg")
        # Yarım kalan üretimde biten kareler yeniden çizilmez.
        if not os.path.isfile(yol):
            ayarla(n)
            s.render.filepath = yol + ".yarim"
            bpy.ops.render.render(write_still=True)
            os.replace(yol + ".yarim", yol)
        print(f"KARE {sira} {toplam} {n + 1} {adet}", flush=True)


def basla():
    with open(sys.argv[sys.argv.index("--") + 1], encoding="utf-8") as f:
        isler = json.load(f)["isler"]
    for i, is_ in enumerate(isler):
        t = time.time()
        ciz(is_, i + 1, len(isler))
        print(f"BITTI {i + 1} {time.time() - t:.2f}", flush=True)


if __name__ == "__main__":
    try:
        basla()
    except Exception:
        import traceback
        traceback.print_exc()
        sys.stderr.flush()
        # Blender betik hatasında 0 ile çıkar; stüdyo hatayı çıkış kodundan anlar.
        os._exit(3)
