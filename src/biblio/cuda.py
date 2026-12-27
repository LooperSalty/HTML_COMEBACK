"""Entraînement par lots sur CUDA. Les entrées et les poids circulent en float32."""
import math
import sys
import torch
from torch.nn import functional as F

if not torch.cuda.is_available():
    sys.exit("CUDA indisponible. Installez PyTorch avec CUDA et un pilote NVIDIA compatible.")

mode, n, h, k, tours = map(int, sys.argv[1:6])
pas = float(sys.argv[6])
device = torch.device("cuda")
raw = torch.frombuffer(bytearray(sys.stdin.buffer.read()), dtype=torch.float32).to(device)
offset = 0
poids = []


def param(*shape):
    global offset
    taille = math.prod(shape)
    p = raw[offset:offset + taille].reshape(shape).clone().requires_grad_()
    offset += taille
    poids.append(p)
    return p


if mode == 0:
    w1, w2, b1, b2 = param(h, n), param(k, h), param(h), param(k)
    donnees = raw[offset:].reshape(-1, n + 1)
    x, y = donnees[:, :n], donnees[:, n].long()

    def logits(indices):
        return F.linear(F.linear(x[indices], w1, b1).tanh(), w2, b2)
else:
    # n caractères, h dimensions, k positions relatives dans le contexte causal.
    emb, sortie, position = param(n, h), param(n, h), param(k)
    tokens = raw[offset:].long()
    y = tokens[1:]
    distances = torch.arange(k, device=device)

    def logits(indices):
        endroits = indices[:, None] - distances
        valeurs = emb[tokens[endroits.clamp_min(0)]]
        requete = valeurs[:, :1]
        scores = (requete * valeurs).sum(-1) / math.sqrt(h) + position
        attention = scores.masked_fill(endroits < 0, -torch.inf).softmax(-1)
        etat = requete[:, 0] + (attention.unsqueeze(-1) * valeurs).sum(1)
        return F.linear(etat, sortie)

indices = torch.arange(len(y), device=device)
lot = min(512, max(1, 4000000 // max(k * h, n, 1)))
optim = torch.optim.Adam(poids, lr=pas, fused=True)


@torch.no_grad()
def mesurer():
    total = torch.zeros((), device=device)
    for ids in indices.split(lot):
        total += F.cross_entropy(logits(ids), y[ids], reduction="sum")
    return (total / len(y)).item()


debut = mesurer()
for _ in range(tours):
    for ids in indices.split(lot):
        optim.zero_grad(set_to_none=True)
        perte = F.cross_entropy(logits(ids), y[ids])
        perte.backward()
        optim.step()

fin = mesurer()
assert perte.is_cuda and all(p.is_cuda and p.grad.is_cuda for p in poids)
torch.cuda.synchronize()
print(f"CUDA | {torch.cuda.get_device_name()} | {tours} tours | perte {debut:.6f} -> {fin:.6f}",
      file=sys.stderr)
resultat = torch.cat([perte.new_tensor([fin])] + [p.detach().flatten() for p in poids])
sys.stdout.buffer.write(resultat.cpu().numpy().tobytes())
