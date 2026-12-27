"""Tests de sélection sans matériel, indépendants du test Rust gpu_reel."""
import unittest
from types import SimpleNamespace as NS
from src.biblio.gpu import choisir


def plateforme(cuda=False, hip=False, mps=False):
    return NS(
        cuda=NS(is_available=lambda: cuda, current_device=lambda: 0,
                get_device_name=lambda: "Radeon" if hip else "GeForce"),
        version=NS(hip="7" if hip else None),
        backends=NS(mps=NS(is_available=lambda: mps)),
        device=lambda nom, i: f"{nom}:{i}",
    )


class Selection(unittest.TestCase):
    def test_amd(self):
        for mode in ("auto", "rocm"):
            self.assertEqual(choisir(plateforme(True, True), mode), ("ROCm", "cuda:0", "Radeon"))

    def test_apple(self):
        for mode in ("auto", "mps"):
            self.assertEqual(choisir(plateforme(mps=True), mode)[:2], ("MPS", "mps:0"))

    def test_nvidia(self):
        self.assertEqual(choisir(plateforme(cuda=True), "auto")[0], "CUDA")

    def test_mauvais_moteur(self):
        for mode, systeme in [("rocm", plateforme(True)), ("cuda", plateforme(True, True)),
                              ("mps", plateforme(True)), ("cpu", plateforme()), ("auto", plateforme())]:
            with self.assertRaises(ValueError):
                choisir(systeme, mode)
