"""Build the original pump assembly sample using only the Python standard library."""
from math import cos, sin, tau
from pathlib import Path
import json
import struct

data = bytearray()
nodes, meshes, views, accessors = [], [], [], []
colors = [(0.04, .31, .72), (.04, .13, .27), (.6, .74, .86), (.94, .38, .04),
          (.09, .16, .24), (.025, .044, .063), (.06, .64, .64)]
materials = [{"pbrMetallicRoughness": {"baseColorFactor": [*c, 1],
              "metallicFactor": .48 if i == 2 else .16, "roughnessFactor": .44}}
             for i, c in enumerate(colors)]
parts = {}


def part(name, parent=0):
    i = len(nodes)
    nodes.append({"name": name})
    if i:
        nodes[parent].setdefault("children", []).append(i)
    parts[i] = {}
    return i


def face(color, *points):
    vertices, normals = parts[len(nodes)-1].setdefault(color, ([], []))
    a, b, c = points[:3]
    x, y, z = (v-u for u, v in zip(a, b))
    i, j, k = (v-u for u, v in zip(a, c))
    n = (y*k-z*j, z*i-x*k, x*j-y*i)
    length = sum(v*v for v in n)**.5
    for p in [a, b, c] + ([a, c, points[3]] if len(points) == 4 else []):
        vertices.append(p)
        normals.append(tuple(v/length for v in n))


def box(color, center, size):
    for axis in range(3):
        for side in [-1, 1]:
            pts = []
            for u, v in [(-1, -1), (1, -1), (1, 1), (-1, 1)]:
                p = (side, side*u, v)
                pts.append(tuple(center[i]+size[i]*p[(i-axis) % 3]/2 for i in range(3)))
            face(color, *pts)


def cyl(color, center, length, radius, axis=0, steps=40):
    def point(side, angle, r):
        v = (side*length/2, r*cos(angle), r*sin(angle))
        return tuple(center[i]+v[(i-axis) % 3] for i in range(3))
    for i in range(steps):
        a, b = i*tau/steps, (i+1)*tau/steps
        face(color, point(-1,a,radius), point(-1,b,radius), point(1,b,radius), point(1,a,radius))
        for side in [-1, 1]:
            face(color, point(side,0,0), point(side,side*a,radius), point(side,side*b,radius))


part("PumpSet")
part("Base")
box(4, (0,-1.04,0), (5.32,.21,1.92))
for z in [-.81,.81]:
    box(1, (0,-1.21,z), (5.24,.14,.22))
    for x in [-2.44,2.44]:
        cyl(2, (x,-.90,z), .08,.08,1,6)
for x in [-1.35,.53,1.79]:
    box(1,(x,-.73,0),(.3,.43,1.06))
    box(0,(x,-.87,0),(.56,.12,1.38))
    for z in [-.56,.56]:
        cyl(2,(x,-.77,z),.08,.075,1,6)

pump = part("Pump")
cyl(0,(-1.32,0,0),.77,.84)
cyl(1,(-.91,0,0),.14,.7)
cyl(0,(-.76,0,0),.18,.56)
cyl(6,(-1.75,0,0),.14,.73)
cyl(0,(-1.85,0,0),.09,.58)
for i in range(12):
    a = tau*i/12
    cyl(2,(-1.84,.65*cos(a),.65*sin(a)),.08,.053,0,6)

part("Inlet",pump)
cyl(1,(-2.20,0,0),.68,.32)
cyl(0,(-2.51,0,0),.13,.54)
cyl(2,(-2.59,0,0),.04,.35)
cyl(5,(-2.618,0,0),.02,.275)
for i in range(8):
    a = tau*i/8
    cyl(2,(-2.61,.44*cos(a),.44*sin(a)),.08,.047,0,6)
part("Outlet",pump)
cyl(0,(-1.34,.89,.26),.78,.27,1)
cyl(6,(-1.34,1.26,.26),.14,.46,1)
cyl(2,(-1.34,1.35,.26),.05,.32,1)
cyl(5,(-1.34,1.383,.26),.02,.23,1)
for i in range(8):
    a = tau*i/8
    cyl(2,(-1.34+.39*cos(a),1.355,.26+.39*sin(a)),.05,.044,1,6)

part("Coupling")
cyl(2,(-.24,0,0),1.06,.21)
cyl(3,(-.26,0,0),.63,.445)
for x in [-.53,-.22,.01]:
    cyl(4,(x,0,0),.036,.46)

motor = part("Motor")
cyl(1,(1.16,0,0),1.94,.62)
cyl(0,(.26,0,0),.18,.70)
cyl(2,(.36,0,0),.055,.705)
for i in range(16):
    cyl(0,(.44+i*.095,0,0),.056,.692)
box(1,(1.14,0,.656),(.8,.31,.09))
box(2,(1.14,0,.711),(.66,.19,.026))
for y in [-.045,.02,.06]:
    box(4,(1.11,y,.73),(.47,.016,.01))
part("Fan",motor)
cyl(1,(2.1,0,0),.16,.714)
cyl(0,(2.31,0,0),.27,.68)
cyl(1,(2.47,0,0),.08,.56)
part("Terminal",motor)
box(1,(1.22,.73,0),(.74,.36,.63))
box(6,(1.22,.94,0),(.81,.09,.7))
for x in [1.,1.37]:
    cyl(2,(x,.75,.36),.14,.10,2,8)
    cyl(5,(x,.75,.44),.05,.065,2,8)


def attribute(points):
    offset = len(data)
    for xyz in points:
        data.extend(struct.pack("<fff", *xyz))
    views.append(dict(buffer=0, byteOffset=offset, byteLength=len(data)-offset, target=34962))
    accessors.append(dict(bufferView=len(views)-1, componentType=5126, count=len(points),
                          type="VEC3", min=list(map(min,zip(*points))), max=list(map(max,zip(*points)))))
    return len(accessors)-1


for index, groups in parts.items():
    if not groups:
        continue
    primitives = []
    for material, (vertices, normals) in groups.items():
        primitives.append(dict(material=material, attributes=dict(
            POSITION=attribute(vertices), NORMAL=attribute(normals))))
    nodes[index]["mesh"] = len(meshes)
    meshes.append(dict(primitives=primitives))
# Animate local translations in the glTF itself, independent of the viewer.
times = [0., 1.2, 2.2, 3.4, 4.]
views.append(dict(buffer=0, byteOffset=len(data), byteLength=4*len(times)))
data.extend(struct.pack("<5f", *times))
clock = len(accessors)
accessors.append(dict(bufferView=len(views)-1, componentType=5126, count=len(times),
                      type="SCALAR", min=[times[0]], max=[times[-1]]))
channels, samplers, inspection = [], [], []
for name, offset in [("Motor", (.72,.67,0)), ("Pump", (-.58,.36,0)),
                     ("Terminal", (0,.62,0)), ("Outlet", (0,.58,0)), ("Fan", (.48,0,0))]:
    index = next(i for i, n in enumerate(nodes) if n["name"] == name)
    rest = (0.,0.,0.)
    track = attribute([rest, offset, offset, rest, rest])
    del views[-1]["target"]
    channels.append(dict(sampler=len(samplers), target=dict(node=index, path="translation")))
    samplers.append(dict(input=clock, output=track, interpolation="LINEAR"))
    # Distinct final pose lets the independent host verify one-shot playback.
    held = attribute([rest, offset, offset, offset, offset])
    del views[-1]["target"]
    inspection.append(dict(input=clock, output=held, interpolation="LINEAR"))
clip = dict(name="Disassemble", channels=channels, samplers=samplers)
inspect_clip = dict(name="Inspect", channels=channels, samplers=inspection)
doc = dict(animations=[clip, inspect_clip], asset={"version":"2.0"}, scene=0, scenes=[dict(nodes=[0])], nodes=nodes,
           meshes=meshes, materials=materials, buffers=[dict(byteLength=len(data))],
           bufferViews=views, accessors=accessors)
header = json.dumps(doc, separators=(",", ":")).encode()
header += b" " * (-len(header) % 4)
glb = struct.pack("<4sIII4s", b"glTF", 2, 28+len(header)+len(data), len(header), b"JSON")
glb += header + struct.pack("<I4s", len(data), b"BIN\x00") + data
(Path(__file__).resolve().parents[1] / "assets/pump.glb").write_bytes(glb)
