# Mesures consommatrices — affichage

Statut : **donnée empirique transmise par un consommateur, non reproduite dans cette session.**
Provenance : chantier Pirates P2-X3-S2-A1, 23 décembre 2026, moteur GPE au pin `9ea92c0`.
Document lié : [`display-r01-contract-review.md`](display-r01-contract-review.md).

## Mesures transmises

Écran de marché illustré rendu hors écran dans le framebuffer CPU du GPE.

| Résolution | Dessin chaud médian | P95 |
|---|---:|---:|
| 960 × 540 | 1,6 ms | 1,8 ms |
| 1920 × 1080 | 6,9 ms | 9,4 ms |
| 2560 × 1440 | 12,5 ms | 17,2 ms |

Pic RSS global observé : **70,5 Mo**.

### Conditions déclarées

- build release natif ;
- deux couches plein écran, trois illustrations de marchandises, parchemin, textes outline et primitives UI ;
- images redimensionnées et mises en cache au chargement ;
- machine locale chargée, variance observée entre exécutions ;
- mesures **CPU du dessin uniquement**, hors présentation, simulation et traitement des entrées ;
- WASM non qualifié.

## Mesuré

- Coût CPU de dessin chaud (médiane et P95) pour cette charge et cette machine, aux trois résolutions.
- Pic RSS global du processus pendant l'essai.
- Tendance approximative : ×4 de pixels (960×540 → 1920×1080) donne ×4,3 de médiane ; ×1,78 de pixels (1080p → 1440p) donne ×1,81 de médiane. Ces ratios restent ceux d'une seule charge et d'une machine chargée.

## Hypothèses et interprétations, non mesurées

- « 1080p envisageable » : plausible, mais **non démontré** par ces chiffres. À 60 FPS le budget est 16,67 ms ; 6,9 ms de dessin médian et 9,4 ms au P95 laissent une marge seulement si présentation, simulation et entrées tiennent dans le reste. Aucune de ces phases n'a été mesurée ici.
- 1440p : le P95 de 17,2 ms dépasse à lui seul 16,67 ms. Pour cette charge et cette machine, le 60 FPS est donc exclu si la présentation ajoute un coût non nul. C'est une conséquence arithmétique du P95 mesuré, pas une mesure de frame time total.
- Linéarité avec le nombre de pixels : cohérente avec les mesures CPU antérieures (Pirates, Smog), mais non établie comme loi.
- Le RSS de 70,5 Mo n'est pas attribuable au seul framebuffer : à 2560×1440, un framebuffer RGBA fait 14,7 Mo. Deux couches, les images et le reste du processus empêchent toute attribution sans mesure séparée.
- Aucune conclusion sur le GPU, le vsync, le DPR, le WASM ou les autres jeux.

## Portée pour les contrats DISPLAY

- Cette donnée ne modifie ni le périmètre ni les critères d'acceptation de DISPLAY-P01 : P01 reste limité à la géométrie commune et au mapping des entrées.
- Elle confirme l'intérêt du protocole de qualification par phases (rasterisation, composition, transfert, présentation, frame time) décrit dans R01 §6, et l'interdiction de déduire une politique automatique d'un seul environnement.
- Elle ne justifie aucune optimisation prématurée du moteur ni aucun changement de résolution par défaut.
- Un choix manuel de résolution reste prioritaire : ces mesures peuvent informer une recommandation, jamais l'imposer.
