#!/usr/bin/env python3
"""Vira o u2netp.onnx no formato pequeno que nucleo/src/recorte.rs lê: a lista de operações e os pesos em 16 bits.

Uso: python3 scripts/modelo.py u2netp.onnx nucleo/modelo/u2netp.bin  (precisa de onnx, onnxruntime e numpy)
O modelo é o U²-Net pequeno (Apache-2.0, https://github.com/xuebinqin/U-2-Net), em ONNX pelo projeto rembg.
"""
import struct
import sys

import numpy as np
import onnx
import onnxruntime as ort

CONV, POOL, RESIZE, CONCAT, ADD, SIGMOID = range(6)
m = onnx.load(sys.argv[1])
peso = {i.name: onnx.numpy_helper.to_array(i) for i in m.graph.initializer}
final = m.graph.output[0].name

# o tamanho de cada saída, medido numa rodada com a entrada de verdade (1 × 3 × 320 × 320)
nomes = [n.output[0] for n in m.graph.node if n.op_type in ("Conv", "Relu", "MaxPool", "Resize", "Concat", "Add", "Sigmoid")]
del m.graph.output[:]
m.graph.output.extend(onnx.helper.make_empty_tensor_value_info(n) for n in nomes)
s = ort.InferenceSession(m.SerializeToString(), providers=["CPUExecutionProvider"])
saidas = s.run(nomes, {s.get_inputs()[0].name: np.zeros((1, 3, 320, 320), np.float32)})
tam = {n: v.shape for n, v in zip(nomes, saidas)}
tam[s.get_inputs()[0].name] = (1, 3, 320, 320)

produz = {n.output[0]: n for n in m.graph.node}
usa = {}
for n in m.graph.node:
    for i in n.input:
        usa.setdefault(i, []).append(n)
# só o que a primeira saída precisa
vivos, pilha = set(), [final]
while pilha:
    x = pilha.pop()
    if x in produz and x not in vivos:
        vivos.add(x)
        n = produz[x]
        pilha += n.input[:1] if n.op_type == "Resize" else list(n.input)

num, ops, pesos = {s.get_inputs()[0].name: 0}, [], []
for n in m.graph.node:
    o = n.output[0]
    if o not in vivos or n.op_type not in ("Conv", "Relu", "MaxPool", "Resize", "Concat", "Add", "Sigmoid"):
        continue
    if n.op_type == "Relu":
        # vai junto com a convolução de cima
        ops[-1][4] = 1
        assert num[n.input[0]] == len(ops) and len(usa[n.input[0]]) == 1
        num[o] = len(ops)
        continue
    ent = [num[i] for i in (n.input[:1] if n.op_type in ("Resize", "Conv") else n.input)]
    _, c, h, w = tam[o]
    a = {x.name: onnx.helper.get_attribute_value(x) for x in n.attribute}
    tipo = {"Conv": CONV, "MaxPool": POOL, "Resize": RESIZE, "Concat": CONCAT, "Add": ADD, "Sigmoid": SIGMOID}[n.op_type]
    k = d = 0
    if tipo == CONV:
        k, d = a["kernel_shape"][0], a["dilations"][0]
        assert a["group"] == 1 and a["strides"] == [1, 1] and a["pads"] == [d * (k // 2)] * 4
        pesos += [peso[n.input[1]].ravel(), peso[n.input[2]].ravel()]
    ops.append([tipo, c, h, w, 0, k, d, ent])
    num[o] = len(ops)
with open(sys.argv[2], "wb") as f:
    f.write(struct.pack("<H", len(ops)))
    for tipo, c, h, w, relu, k, d, ent in ops:
        f.write(struct.pack("<BHHHBBBB", tipo, c, h, w, relu, k, d, len(ent)) + struct.pack(f"<{len(ent)}H", *ent))
    f.write(np.concatenate(pesos).astype("<f2").tobytes())
print(len(ops), "operações")
