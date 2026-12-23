# DISPLAY-P01-Q01 — Recette utilisateur et acceptation

Candidat : `9166cfb599f1d2cfa7ce86db5a63d94001d4310e`
Base : `9ea92c068795f4e924b4cb9dd50cbb9ff13d3ef5`
Date : 2026-12-23
Statut : **recette favorable avec réserves explicites**.

Ce document distingue les preuves automatisées, reproductibles dans le dépôt,
des déclarations de l'utilisateur sur sa machine Windows.

## 1. Preuves automatisées

| Preuve | Résultat | Source |
|---|---|---|
| WSLg natif : mapping host/enfant sur une grille de points, modes Integer et Fit, bounds variables | **73/73 PASS** | `evidence/q01/verify.log`, vérificateur indépendant `verify_probe.py` |
| Resize sans mouvement du pointeur sous WSLg | PASS : `(100,50)` → `(49,137)` après 960×612 → 960×300, retour `(100,50)` | `evidence/q01/probe.log` |
| Perte de focus sous WSLg | PASS : pointeur remis à `None`, focus enfant `false`, reprise `true` | `evidence/q01/probe.log` |
| Web headless Chromium : démarrage WASM/winit | PASS, handoff winit attendu | `evidence/q01/web-smoke.log` |
| Web headless : adaptateur WebGPU | SwiftShader identifié (`vendor=google`, `architecture=swiftshader`) | `evidence/q01/web-smoke.log` |
| Web headless : resize canvas | PASS, backing 960×540 → 640×360 | `evidence/q01/web-smoke.log` |
| Web headless : rendu visuel | **NON CONCLUANT**, capture blanche y compris sur `web_demo` inchangé | `evidence/q01/web-smoke.png` |
| Exécuteurs Windows | Construits en PE32+ x86-64, CRT statique, imports système seulement ; **non exécutés par l'agent** | `evidence/windows-build-static.log` |

## 2. Déclarations utilisateur

Ces résultats proviennent de la recette manuelle de l'utilisateur sur sa machine
Windows 11 équipée d'une RTX 5060 Ti. Ils ne sont pas reproduits par l'agent.

| Cas | Déclaration | Interprétation |
|---|---|---|
| Windows natif A1 à A8 | favorable | Fit nominal, souris, frontières, resize sans mouvement, géométrie enfant, plein écran |
| Fenêtres d'outil | favorable | ouverture, interaction, resize, modes, fermeture |
| Chromium Windows, harnais Web | favorable | page servie, harnais fonctionnel |
| Adaptateur WebGPU matériel | **non confirmé explicitement** | la valeur exacte de l'adaptateur reste à consigner |
| Tactile réel | **NOT TESTED** | aucun périphérique tactile qualifié |

## 3. Matrice de la recette

| Scénario | Résultat | Nature |
|---|---|---|
| Q01 Fit historique, nominal | PASS | automatisé WSLg |
| Q01 resize et letterboxing | PASS | automatisé WSLg |
| Q02 présentation Integer hébergée | PASS | automatisé WSLg |
| Q02 présentation Fit fractionnaire | PASS | automatisé WSLg |
| Q02 souris coins/centre/frontières/hors domaine | PASS | automatisé WSLg |
| Q02 tactile | NOT TESTED | pas de périphérique tactile |
| Q03 resize sans mouvement | PASS | automatisé WSLg |
| Q03 géométrie enfant sans resize host | PASS | automatisé WSLg |
| Q03 focus perdu/repris | PASS | automatisé WSLg |
| Q03 fenêtre d'outil | PASS | déclaration utilisateur |
| Q04 WASM/WebGPU démarrage | PASS | automatisé Chromium headless |
| Q04 resize canvas | PASS | automatisé Chromium headless |
| Q04 rendu visuel Web | NON CONCLUANT en headless | capture blanche connue |
| Q04 harnais Chromium Windows | PASS | déclaration utilisateur |
| Q04 adaptateur matériel | NON CONFIRMÉ | à relever |
| Q04 tactile Web | NOT TESTED | pas de périphérique tactile |
| Windows natif A1-A8 | PASS | déclaration utilisateur |

## 4. Réserves

- L'adaptateur WebGPU matériel n'a pas été identifié explicitement.
- Le tactile réel reste non testé sur natif et Web.
- La capture visuelle Web headless n'est pas un critère de rendu ; elle est
  bloquée par le harnais, pas par le candidat.
- Les exécuteurs Windows n'ont pas été lancés par l'agent.
- Le host reste en Fit historique ; Integer n'est qualifié que dans
  `PixelGameHost`.

L'acceptation porte sur le candidat `9166cfb` et ces réserves ; elle n'implique
aucune migration de consommateur.
