"""Moteur FP32 commun à la VM H2B et aux binaires natifs."""
import math
import os
import sys


def choisir(torch, choix):
    choix = choix.strip().lower()
    if choix not in ("auto", "cuda", "rocm", "mps"):
        raise ValueError("HTML2_GPU doit valoir auto, cuda, rocm ou mps.")
    # PyTorch HIP utilise le même espace de noms que CUDA.
    hip = bool(getattr(torch.version, "hip", None))
    if choix in ("auto", "cuda", "rocm") and torch.cuda.is_available():
        backend = "ROCm" if hip else "CUDA"
        if choix in ("auto", backend.lower()):
            return backend, torch.device("cuda", torch.cuda.current_device()), torch.cuda.get_device_name()
    mps = getattr(torch.backends, "mps", None)
    if choix in ("auto", "mps") and mps is not None and mps.is_available():
        nom = getattr(torch.backends.mps, "get_name", lambda: "Apple Metal")()
        return "MPS", torch.device("mps", 0), nom
    raise ValueError(
        f"GPU indisponible (HTML2_GPU={choix}). Vérifiez le pilote, HTML2_PYTHON "
        "et votre installation PyTorch CUDA (NVIDIA), ROCm (AMD) ou MPS (Mac)."
    )


def entrainer(torch, backend, device, nom):
    from torch.nn import functional as F
    mode, n, h, k, tours = map(int, sys.argv[1:6])
    pas = float(sys.argv[6])
    raw = torch.frombuffer(bytearray(sys.stdin.buffer.read()), dtype=torch.float32).to(device)
    offset = 0
    poids = []


    def param(*shape):
        nonlocal offset
        taille = math.prod(shape)
        p = raw[offset:offset + taille].reshape(shape).clone().requires_grad_()
        offset += taille
        poids.append(p)
        return p


    if mode == 0:
        w1, w2, b1, b2 = param(h, n), param(k, h), param(h), param(k)
        donnees = raw[offset:].reshape(-1, n + 1)
        x, y = donnees[:, :n], donnees[:, n].long().contiguous()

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
    optim = torch.optim.Adam(poids, lr=pas, fused=(backend == "CUDA"), foreach=False)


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
    if any(t.device != device for t in (raw, perte, *poids)) or any(
            p.grad is None or p.grad.device != device for p in poids):
        raise RuntimeError("Les gradients et les poids doivent rester sur le GPU choisi.")
    if backend == "MPS":
        torch.mps.synchronize()
    else:
        torch.cuda.synchronize(device)
    print(f"{backend} | {nom} | {tours} tours | perte {debut:.6f} -> {fin:.6f}", file=sys.stderr)
    resultat = torch.cat([perte.new_tensor([fin])] + [p.detach().flatten() for p in poids])
    sys.stdout.buffer.write(resultat.cpu().numpy().tobytes())


def main():
    os.environ["PYTORCH_ENABLE_MPS_FALLBACK"] = "0"
    try:
        import torch
        import numpy
    except ImportError as exc:
        sys.exit(f"Installez PyTorch avec accélération GPU et NumPy dans HTML2_PYTHON ({exc}).")
    try:
        backend, device, nom = choisir(torch, os.getenv("HTML2_GPU", "auto"))
        if sys.argv[1:] == ["--probe"]:
            x = torch.ones((2, 2), device=device, requires_grad=True)
            (x @ x).sum().backward()
            if x.grad.device != device or x.grad.sum().item() != 16:
                raise RuntimeError("Échec du test de gradient.")
            print(f"{backend} | {nom} | PyTorch {torch.__version__} | gradient OK")
        else:
            entrainer(torch, backend, device, nom)
    except (ValueError, RuntimeError) as exc:
        sys.exit(f"HTML_COMEBACK GPU — {exc}")


if __name__ == "__main__":
    main()
