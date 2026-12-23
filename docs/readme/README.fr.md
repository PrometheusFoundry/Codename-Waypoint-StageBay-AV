<div align="center">

[English](../../README.md) · **Français**

# 🎛️ StageBay

### *Chaque mètre de câble, expliqué.*

**Transformez les plans AV et les feuilles de tirage en un métré de câbles que vous pouvez vraiment défendre :<br>
des routes mesurées sur le plan, une liste de câbles propre pour l'équipe, et un reçu pour chaque longueur.**

> **StageBay est le guichet unique des techniciens AV.** Le métré de câbles est la fondation, et d'autres modules sont prévus par-dessus. **CablePath** est le module de métré de câbles. Le produit s'appelait « CablePath AV » jusqu'au 2026-12-19 ; les noms de crates, l'identifiant de l'application et les formats de fichier n'ont pas changé.

| Module | Contenu | État |
|---|---|---|
| **CablePath** (noyau) | Plans, routes mesurées, métré, feuilles de tirage, stock, validation, exports, sauvegardes | ✅ Livré · données synthétiques |
| **Étiquettes** | Étiquettes de câble sur planches Avery, remplissage `{champ}`, CSV des champs | 🧪 Livré (`crates/labels`) : modèle, lignes du métré vers étiquettes, PDF de planche, export depuis l'application. Dimensions imprimées NON VÉRIFIÉES ; fenêtre et impression NON EXÉCUTÉES |
| **Médias et lecture** | Préparation et lecture de médias dans le contexte de production | 📋 Prévu. Portée, formats et intégrations à définir et à valider |
| **Schéma de signal** | Appareils, liens avec limites en mètres, constats dans Validation | 🧪 Partiel (`crates/signalflow`, migration 14, un écran). Pas de ports, de baie ni de canevas. Limites HDMI, SDI et Dante NON VÉRIFIÉES |
| **Mur DEL** | Dimensionnement, processeurs, lignes de données et d'alimentation | 📋 Prévu. Seul le restylage de la fenêtre s'est inspiré de ledwalltool |
| **Minuteries et synchro** | Déroulement du spectacle, comptes à rebours | 🧪 Partiel (`crates/timing`, migration 15, une carte Conduite, un espace Mode direct avec horloge et compte à rebours). Pas de déclenchement de cues ; horloge en direct NON EXÉCUTÉE dans une vraie fenêtre |

Le plan et la revue des licences des dépôts de référence sont dans [`docs/design/integration-plan-2026-12-19.md`](../design/integration-plan-2026-12-19.md). Les crédits sont [au bas de cette page](#crédits-et-références).

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Leptos](https://img.shields.io/badge/UI-Leptos_0.8-EF3939?style=for-the-badge)](https://leptos.dev/)
[![Tauri](https://img.shields.io/badge/Shell-Tauri_2-24C8D8?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![WebAssembly](https://img.shields.io/badge/WASM-654FF0?style=for-the-badge&logo=webassembly&logoColor=white)](https://webassembly.org/)

[![Hors ligne](https://img.shields.io/badge/exécution-100%25_hors_ligne-2EA44F?style=for-the-badge)](#-les-règles-quon-ne-casse-pas)
[![Zéro nuage](https://img.shields.io/badge/appels_nuage-zéro-2EA44F?style=for-the-badge&logo=icloud&logoColor=white)](#-les-règles-quon-ne-casse-pas)
[![Windows · macOS prévu](https://img.shields.io/badge/plateforme-Windows_·_macOS_prévu-0078D6?style=for-the-badge&logo=windows&logoColor=white)](../decisions/ADR-0002-desktop-stack.md)
[![Statut](https://img.shields.io/badge/statut-prototype_·_données_synthétiques-F59E0B?style=for-the-badge)](#-où-on-en-est)

<sub>Conçu par un directeur technique AV au Palais des congrès de Montréal, pour les équipes qui veulent une raison derrière chaque chiffre.</sub>

</div>

---

## 📑 Sommaire

- [🎬 Le pitch](#-le-pitch)
- [🧾 Une longueur avec reçus](#-une-longueur-avec-reçus)
- [🖥️ À quoi ça ressemble aujourd'hui](#️-à-quoi-ça-ressemble-aujourdhui)
- [🧭 En un coup d'œil](#-en-un-coup-dœil)
- [🛠️ Fonctionnalités : livrées ou en banc d'essai](#️-fonctionnalités--livrées-ou-en-banc-dessai)
- [🧱 Architecture](#-architecture)
- [📜 Les règles qu'on ne casse pas](#-les-règles-quon-ne-casse-pas)
- [📍 Où on en est](#-où-on-en-est)
- [🗺️ Feuille de route](#️-feuille-de-route)
- [🚀 Compiler soi-même](#-compiler-soi-même)
- [🗂️ Carte du dépôt](#️-carte-du-dépôt)
- [🤖 Comment c'est construit](#-comment-cest-construit)
- [❓ FAQ](#-faq)

---

## 🎬 Le pitch

Imaginez le jour du montage. Salle de bal, trois salles, quarante départs d'enceintes, un rack dans le coin du fond.
Quelqu'un demande : *« Pourquoi ce tirage fait 30 mètres et pas 25 ? »*

La réponse habituelle, c'est un haussement d'épaules, un tableur que personne d'autre ne comprend, et le pif d'un technicien.
**La réponse de StageBay, c'est une ventilation :**

> La route fait **18,4 m** mesurés sur le plan, plus **6 m** de montée verticale et **1,5 m** de
> mou approuvé. Ça fait **25,9 m** requis, donc on tire un câble de stock de **30 m** du catalogue
> `CAT-2026-01`. Chaque chiffre renvoie à l'entité du plan ou à la règle approuvée dont il provient.

Et quand il n'y a aucune preuve pour une longueur ? L'application **ne devine pas**. Elle affiche
**`NON RÉSOLU`** en grosses lettres rouges, explique pourquoi, et bloque l'approbation tant qu'un humain ne l'a pas corrigée.

C'est toute la philosophie : **déterministe, traçable, révisable, hors ligne.**

---

## 🧾 Une longueur avec reçus

Chaque longueur calculée est une pile de contributions nommées. Rien ne se cache dans un facteur fudge.

```text
Route R-001                                   source                     longueur
──────────────────────────────────────────────────────────────────────────────────
  segment S1                                  synthetic.dxf#S1           12,400 m
  segment S2                                  synthetic.dxf#S2            6,000 m
                                                        chemin mesuré    18,400 m
  + montée verticale                          VerticalTransition r1       6,000 m
  + mou                                        Slack r1                    1,500 m
                                                      longueur requise    25,900 m
  ➜ stock sélectionné                         catalogue CAT-2026-01      30,000 m
```

<sub>Chiffres tirés de la fixture synthétique `R-001` des tests du cœur de calcul.</sub>

Sous le capot :

- 📏 **Les longueurs sont des micromètres entiers**, pas des flottants. Aucune dérive d'arrondi, aucune surprise du type `0.1 + 0.2`.
- 📐 **L'impérial est l'affichage principal de l'équipe :** pieds et pouces au 1/16 po, arrondis au supérieur. Le métrique est pris en charge partout ([ADR-0004](../decisions/ADR-0004-measurement-service.md)).
- 🧮 **Les unités sont explicites.** Un plan sans unités déclarées n'est pas silencieusement traité en millimètres.
- ✅ **Les règles ne comptent qu'une fois approuvées.** Une règle de mou sans approbateur ni date est exclue et signalée. Le mou est un pourcentage avec un min et un max par famille de câble, et requiert une approbation ([ADR-0003](../decisions/ADR-0003-slack-percent-and-cable-joins.md)).
- 🧷 **Chaque contribution porte une référence de source**, pour qu'un réviseur puisse remonter jusqu'à la preuve.

---

## 🖥️ À quoi ça ressemble aujourd'hui

L'espace de travail actuel, capturé dans une vraie fenêtre Tauri sous Linux, avec des fichiers synthétiques seulement.

<table>
<tr>
<td width="50%" align="center"><b>📐 Vue en plan et tracé de route</b></td>
<td width="50%" align="center"><b>🧾 Métré et rapprochement de la feuille de tirage</b></td>
</tr>
<tr>
<td><img src="../screenshots/plan-workspace-synthetic.png" alt="Plans : DXF synthétique de chemin de câbles en arc avec le câble C-001 tracé le long d'un arc mesuré, run partagé PC-01, détails de route avec la longueur NON RÉSOLU jusqu'au choix d'un type de câble, table de métré en dessous"></td>
<td><img src="../screenshots/takeoff-reconciliation-synthetic.png" alt="Métré : cinq câbles d'une feuille de tirage PDF synthétique, rapprochement listant les lignes sans route tracée et MON-09 sans destination"></td>
</tr>
<tr>
<td>Une route tracée sur le plan et mesurée en pi-po (arc inclus), réutilisée via le run partagé <code>PC-01</code>. Pas encore de type de câble, donc le total reste <b>NON RÉSOLU</b>.</td>
<td>Une feuille de tirage appliquée après révision. Le rapprochement signale ce qui ne concorde pas (pas encore de route, une destination manquante) et ne change rien de lui-même.</td>
</tr>
</table>

<details>
<summary><b>Plus d'écrans</b></summary>
<br>
<img src="../screenshots/pullsheet-review-synthetic.png" alt="Révision d'une feuille de tirage pour un PDF synthétique de deux pages : ligne d'en-tête, correspondance des colonnes avec valeurs d'exemple, problèmes nommés par page, lignes à ajouter, Appliquer et Annuler">
<br><sub>Révision de feuille de tirage (PDF synthétique) : ligne d'en-tête, correspondance des colonnes, problèmes nommés par page, puis Appliquer.</sub>
<br><br>
Écrans antérieurs :
<a href="../screenshots/command-center-synthetic.png">centre de commande</a> et
<a href="../screenshots/plan-tracing-synthetic.png">premier tracé de plan</a> (2026-11-17), et le tout premier prototype,
<a href="../screens/ui-resolved.png">route résolue R-001</a> et
<a href="../screens/ui-unresolved.png">route non résolue R-002</a>.
</details>

---

## 🧭 En un coup d'œil

| | |
|---|---|
| 🎯 **Quoi** | Application de bureau locale d'abord pour les métrés de routes de câbles AV et les listes de câbles |
| 👷 **Pour qui** | Concepteurs de systèmes AV, directeurs techniques, équipes de production, et quiconque signe le métré |
| 📥 **Entrées** | Plans DXF (import, vue en plan, tracé de route). Feuilles de tirage en CSV/TXT, Excel/OpenDocument, et PDF texte (expérimental). CSV de stock de parc de location. CSV de bibliothèque de câbles. Les dessins DWG et PDF ne sont pas encore pris en charge |
| 📤 **Sorties** | Liste de câbles et métré de routes exportés en CSV, XLSX et PDF, dans les unités du projet. Les révisions gelées et approuvées sont prévues |
| 🦀 **Pile** | Rust partout : crates de domaine et d'adaptateurs purs, UI Leptos compilée en WASM, enveloppe de bureau Tauri 2 |
| 🔌 **Réseau** | Aucun à l'exécution. Pas d'IA hébergée, pas de télémétrie, pas de compte, pas de clés d'API |
| 🧪 **Données dans ce dépôt** | Fixtures synthétiques seulement. Les vrais plans et feuilles de tirage clients ne vont jamais dans git |

---

## 🛠️ Fonctionnalités : livrées ou en banc d'essai

Des étiquettes honnêtes, rien de plus. « Livré » signifie des tests automatisés et des exécutions dans le nuage sur des données synthétiques. Rien n'est revendiqué au-delà.

| | Fonctionnalité | Statut |
|---|---|---|
| 🧮 | Cœur de calcul déterministe : segments, transitions verticales, mou, mesuré-avant-stock, µm entiers | ✅ Livré · tests automatisés sur données synthétiques |
| 📦 | Sélection de longueur de stock depuis un catalogue versionné, plus l'import du stock de parc de location | ✅ Livré · données synthétiques |
| 🚩 | Constats (les erreurs bloquent, les avertissements expliquent) ; les longueurs non résolues le restent | ✅ Livré |
| 🧷 | Provenance sur chaque contribution (réf. de source, ID de règle, révision de catalogue) | ✅ Livré |
| 📐 | Import DXF dans l'application, vue en plan, tracé de route sur le plan | ✅ Livré · DXF synthétique |
| 📏 | Arcs de bombement (bulge) mesurés, points libres, confirmation de l'unité du dessin et étalonnage (*Étalonner*) | ✅ Livré · DXF synthétique |
| ✏️ | Édition de route : re-tracer, glisser, insérer et supprimer des poignées | ✅ Livré · données synthétiques |
| 🔗 | Runs partagés (`PC-nn`) réutilisés par plusieurs câbles | ✅ Livré · données synthétiques |
| 📚 | Bibliothèque de câbles : types et longueurs propres, archivage, historique, import/export CSV | ✅ Livré · données synthétiques |
| 💾 | Stockage de projet : dossier `*.cablepath`, SQLite, migrations 1–15, sauvegarde avant migration, enregistrer/rouvrir, annuler | ✅ Livré · données synthétiques |
| 🧾 | Feuilles de tirage : aperçu préparé et diff avant application, choix de l'en-tête, correspondance manuelle des colonnes, lecture enregistrée par modèle | ✅ Livré · CSV/TXT, XLSX/XLS/ODS (ADR-0005) |
| 🔗 | Liens feuille de tirage ↔ route, constats de rapprochement (extrémité manquante, écart de quantité, pas de route) | ✅ Livré · données synthétiques |
| ✍️ | Éditions manuelles conservées à côté des valeurs d'origine, avec historique en ajout seul | ✅ Livré · données synthétiques |
| 📄 | Feuilles de tirage en PDF texte | 🧪 Expérimental (ADR-0006). Scans refusés. Aucun vrai PDF client testé |
| 📤 | Exports : CSV, XLSX, PDF dans les unités du projet | ✅ Livré · données synthétiques. Export des valeurs éditées NON EXÉCUTÉ |
| 🖥️ | UI de bureau en français : tableau de bord, projets, plans, métré, bibliothèque, rapports, réglages | ✅ Livré · données synthétiques |
| 🪟 | Enveloppe Tauri 2 avec 78 commandes minces `#[tauri::command]` (comptées dans `apps/desktop-tauri/src-tauri/src/lib.rs`) au-dessus du cœur applicatif | ✅ Livré · vérifié dans une vraie fenêtre Linux. Exécution Windows des dernières étapes NON EXÉCUTÉE |
| 💾 | Sauvegardes : copie vérifiée sur demande (Réglages), sauvegarde avant mise à jour, restauration comme nouveau projet | 🧪 Livré, partiel (PARTIELLEMENT VÉRIFIÉ dans ses handoffs) · données synthétiques. Vraie fenêtre Tauri NON EXÉCUTÉE ([handoff](../handoffs/gideon-restore-2026-12-19.md)) |
| 🗂️ | Gestionnaire de métré : tri, groupes, multisélection, type en lot, De/À en lot, export de la sélection | ✅ Livré · données synthétiques |
| ✅ | Validation : vérifications du projet avec correctifs, dans le métré et avant l'export, dispositions des avertissements dans les exports | ✅ Livré · données synthétiques |
| ⌨️ | Palette de commandes et raccourcis clavier configurables | ✅ Livré · données synthétiques |
| 🏷️ | Étiquettes de câble : planches Avery, remplissage `{champ}`, CSV, lignes du métré, PDF de planche, export depuis l'application | 🧪 Livré · données synthétiques. Dimensions NON VÉRIFIÉES sur une page imprimée. Fenêtre, impression et lecteur PDF NON EXÉCUTÉS. Le handoff de l'UI des étiquettes n'a pas exécuté les tests desktop-ui (plantage du compilateur sur ce PC) |
| 🗄️ | Archive de projet : zip avec base, originaux, exports et manifeste SHA-256, avec vérification | ✅ Livré · vérifié dans une vraie fenêtre Linux, données synthétiques (ADR-0007). Windows et macOS NON EXÉCUTÉS. Pas de restauration depuis une archive |
| 📑 | Liste de sortie depuis l'inventaire du matériel avec vérification des manques, CSV | ✅ Livré · données synthétiques. Profils d'appareils (étape 2) non commencés. Windows NON EXÉCUTÉ |
| 📤 | Export DXF annoté : polylignes de routes et longueurs sur un calque | 🧪 Livré · ouverture dans un visualiseur CAO NON EXÉCUTÉE |
| 🧱 | Essai DWG : lire un DWG synthétique par conversion ([ADR-0008](../decisions/ADR-0008-dwg-import-spike.md)) | 🧪 Essai seulement. Vrai DWG AutoCAD NON EXÉCUTÉ. Non livré ; décision ouverte |
| 🔌 | Schéma de signal : appareils, liens, limites en mètres, constats dans Validation | 🧪 Partiel · données synthétiques. Tests UI et vraie fenêtre NON EXÉCUTÉS |
| ⏱️ | Conduite et espace Mode direct | 🧪 Partiel · données synthétiques. Pas de déclenchement de cues. Heure de début et horloge en fenêtre NON EXÉCUTÉES |
| 🌐 | Interface français et anglais (sélecteur, catalogue à clés françaises, tranches 1 à 4a) | 🧪 Partiel. Les fichiers d'export restent en français (décision en attente). Fenêtre anglaise sous Windows NON EXÉCUTÉE |
| 🧭 | Coque de travail : dix espaces dans la barre du bas, volets redimensionnables, taille du texte, arbre de l'explorateur et onglets du métré | 🧪 Livré dans les handoffs, testé en unitaire/SSR. Captures en vraie fenêtre NON EXÉCUTÉES pour la plupart ; plusieurs espaces sont des maquettes marquées *à venir* |
| 🧩 | Mur DEL, projection, serveur média, audio, conception réseau, gestionnaire d'équipement | 📋 Prévu ([feuille de route maîtresse](../roadmap/master-spec-2026-12-20.md), PROPOSÉ) |
| 🕰️ | Révisions de métré immuables et flux d'approbation | 📋 Prévu |
| 📜 | Affichage de l'historique des éditions dans l'UI | 📋 Prévu |
| 📄 | Dessins PDF (import, étalonnage, tracé) | 📋 Prévu |
| 🧱 | Lecture directe du DWG | ⛔ Reporté ([ADR-0001](../decisions/ADR-0001-cad-ingestion.md), encore proposé) |
| 📈 | Comparaison avec listes historiques (preuve seulement, ne change jamais une longueur) | 📋 Prévu |
| 🎛️ | Métré en direct (spéc. de refonte §10) | 📋 Prévu · prochaine étape |
| 🔒 | Acceptation sur un vrai dessin AutoCAD et une vraie feuille de tirage | ⛔ Bloqué : requiert un échantillon autorisé et assaini |
| 🏟️ | Lots de règles et de catalogues partagés par site pour les équipes multi-DT | 💡 Proposé |

---

## 🧱 Architecture

Des couches propres, une seule direction de dépendance. Le calcul ne sait jamais qu'une UI, une base de données ou un format de fichier existe.

```mermaid
flowchart LR
    subgraph Inputs["📥 Entrées"]
        DXF["Plans DXF"]
        PDFD["Dessins PDF"]
        PULL["Feuilles de tirage<br/>CSV · XLSX · PDF texte"]
        STOCK["CSV stock location<br/>CSV bibliothèque"]
    end

    subgraph Adapters["🔌 Adaptateurs"]
        CAD["crates/cad<br/>adaptateur plan DXF"]
        PS["crates/pullsheet<br/>lecteur de feuille de tirage"]
        INV["crates/inventory<br/>familles de stock"]
        EXP["crates/export<br/>CSV · XLSX · PDF"]
        DB[("crates/project-store<br/>SQLite *.cablepath")]
    end

    subgraph Core["🧠 Cœur"]
        APP["crates/app-core<br/>couche applicative"]
        DOM["crates/domain<br/>calcul pur, µm entiers"]
        DTO["crates/app-dto<br/>contrat UI"]
    end

    subgraph Desktop["🖥️ Bureau"]
        UI["apps/desktop-ui<br/>Leptos → WASM"]
        SHELL["Enveloppe Tauri 2"]
    end

    DXF --> CAD
    PDFD -.-> CAD
    PULL --> PS
    STOCK --> INV
    CAD --> APP
    PS --> APP
    INV --> APP
    APP <--> DB
    APP --> DOM
    DOM --> DTO --> UI --> SHELL
    APP --> EXP

    classDef built fill:#14532d,stroke:#22c55e,color:#fff
    classDef planned fill:#3f3f46,stroke:#a1a1aa,color:#fff,stroke-dasharray: 5 5
    class DOM,DTO,APP,UI,SHELL,DB,CAD,PS,INV,EXP,DXF,PULL,STOCK built
    class PDFD planned
```

<sub>🟩 livré (données synthétiques, testé) · ⬜ pointillés = prévu. Les dessins PDF sont la seule entrée prévue.</sub>

Pourquoi cette pile ? Tout est dans [ADR-0002](../decisions/ADR-0002-desktop-stack.md) : un petit installeur,
un cœur Rust qui réutilise le spike DXF éprouvé, et des types d'UI partagés avec le cœur (`app-dto`) pour que l'écran
ne puisse pas dériver du calcul. La stratégie CAO
(DXF R2000+ d'abord, DWG direct reporté) est dans [ADR-0001](../decisions/ADR-0001-cad-ingestion.md), encore marqué proposé.
Les tableurs et les PDF de feuilles de tirage sont couverts par [ADR-0005](../decisions/ADR-0005-xlsx-pull-sheets.md) et [ADR-0006](../decisions/ADR-0006-pdf-pull-sheets.md).

---

## 📜 Les règles qu'on ne casse pas

Ce sont les non-négociables. Elles sont dans [`CLAUDE.md`](../../CLAUDE.md) et appliquées en révision.

| | Règle |
|---|---|
| 🛜 | **Fonctionne hors ligne.** Pas d'IA hébergée, de service nuage, d'API payante, de télémétrie ni d'appel réseau requis. Jamais. |
| 🎲 | **Pas de devinette.** Une preuve manquante reste `NON RÉSOLU`. Une longueur n'est jamais inventée ni remplie en silence. |
| 🧾 | **Chaque résultat est traçable :** unités, méthode, sources, versions de règle et de catalogue, version du moteur, historique des dérogations. |
| ✍️ | **Les humains révisent avant l'approbation.** Métré éditable, puis une révision gelée, puis l'export. L'étape de révision gelée est encore prévue. |
| 🗄️ | **Les originaux sont sacrés.** Les valeurs brutes analysées sont conservées ; les imports sont préparés, transactionnels, répétables et comparés par diff. |
| 📚 | **L'historique est une preuve, pas un modèle.** Les anciennes listes de câbles peuvent être comparées, jamais utilisées pour changer discrètement des longueurs. |
| 🧱 | **Domaine pur.** Les calculs ne dépendent pas de l'UI, de la persistance ni des analyseurs. Les formats vivent derrière des adaptateurs. |

---

## 📍 Où on en est

> **En bref :** le cœur de calcul, le stockage de projet, le tracé DXF, les bibliothèques, les exports et les feuilles de tirage sont
> livrés et testés sur des données synthétiques. Les révisions et l'approbation viennent ensuite. Les vrais fichiers clients sont encore bloqués.

- 🧠 **Cœur de calcul :** Rust pur, micromètres entiers, mesuré avant stock. Les sommes au-dessus de 2^53 µm sont refusées, jamais arrondies.
- 📐 **Vue en plan et tracé :** import DXF dans l'application, routes tracées sur le plan, arcs de bombement mesurés, confirmation d'unité et étalonnage. Démontré sur DXF synthétique seulement.
- 💾 **Stockage de projet :** dossier `*.cablepath` avec SQLite, migrations 1–15, une sauvegarde avant toute migration, enregistrer, rouvrir et annuler.
- 📚 **Bibliothèques et stock :** bibliothèque de câbles avec import et export CSV, et import du stock de parc de location.
- 🧾 **Feuilles de tirage :** lecture préparée avec un diff avant application, correspondance des colonnes, constats de rapprochement, et éditions manuelles conservées à côté des valeurs d'origine.
- 📤 **Exports :** CSV, XLSX et PDF dans les unités du projet. Les PDF de feuilles de tirage sont expérimentaux.
- 🧪 **Vérifications :** `cargo test --workspace --exclude cablepath-desktop-tauri` a donné 476 passés, 0 échec le 2026-11-28 (nuage Linux). Les handoffs plus récents notent des nombres plus élevés, le dernier étant 553 passés, 0 échec dans le handoff de l'archive (2026-12-19) ; un essai frais le 2026-12-20 (main à a815e6e, nuage Linux, `--locked`) a donné 618 passés, 0 échec ([handoff](../handoffs/gideon-docs-refresh-2026-12-20.md)). Les derniers handoffs rapportent aussi clippy, une compilation wasm32 et une vraie fenêtre Tauri pilotée sous Linux avec des entrées synthétiques.
- 💾 **Sauvegardes et reprise :** sauvegarde sur demande, avant mise à jour, et restauration comme nouveau projet. Autour : gestionnaire de métré, validation, palette de commandes, raccourcis.
- ⚠️ **Non exécuté :** les dernières étapes sous Windows (NON EXÉCUTÉ). Tout vrai fichier client (NON EXÉCUTÉ).
- 🧩 **Modules de plateforme (PR 52 à 100) :** étiquettes avec export PDF, schéma de signal, conduite, espace Mode direct, liste de sortie, archive de projet, export DXF annoté, essai DWG, sélecteur français/anglais et coque de travail restylée. Chacun est partiel et synthétique seulement ; voir le tableau plus haut et les [handoffs](../handoffs/).
- 📋 **Encore ouvert :** révisions immuables et approbation, affichage de l'historique des éditions, dessins PDF, livraison du DWG, comparaison historique, métré en direct (spéc. de refonte §10), et tout ce que la [feuille de route maîtresse](../roadmap/master-spec-2026-12-20.md) contient au-delà.
- ⛔ **Blocage :** la vraie acceptation requiert un dessin et une feuille de tirage autorisés et assainis sur le PC. Rien venant d'un client n'est jamais commité.

Tout ici fonctionne sur des **données synthétiques**. Aucun vrai dessin de site ou de client n'a encore été importé,
et nous ne revendiquons pas la prise en charge de ce que nous n'avons pas démontré. La preuve de chaque étape est dans les
[handoffs](../handoffs/), par exemple [la lecture PDF de feuilles de tirage](../handoffs/gideon-pullsheet-pdf-2026-11-28.md)
et [l'édition de route](../handoffs/gideon-route-editing-2026-11-25.md).

---

## 🗺️ Feuille de route

Ensuite, par ordre de dépendance :

1. **Révisions et approbation :** révisions de métré immuables, une révision gelée qu'une personne approuve, et l'export de la sortie approuvée.
2. **Historique des éditions dans l'UI :** montrer la piste des dérogations que le stockage conserve déjà.
3. **Métré en direct** (spéc. de refonte §10) et les jalons restants.
4. **Modules de plateforme :** terminer le schéma de signal (ports, baie, canevas) et la conduite (déclenchement de cues), puis le mur DEL, et l'échange avec StageBay Media Server une fois sa portée confirmée. L'ordre de phases proposé (A à J) est dans [`docs/roadmap/master-spec-2026-12-20.md`](../roadmap/master-spec-2026-12-20.md) ; il attend la révision de le responsable du projet.
5. **Plus tard :** dessins PDF, DWG direct (seulement après la décision de licence), comparaison avec listes historiques, une exécution Windows des dernières étapes, une vérification macOS à la main, et l'acceptation sur de vrais échantillons.

Le plan jalon par jalon, avec dépendances, preuves et blocages, est dans
[`docs/roadmap.md`](../roadmap.md). Les statuts de ses jalons ont été rafraîchis le 2026-12-20 (voir sa section 0) ; les
handoffs restent la preuve. Le plan d'origine est
[`docs/av-cable-calculator-implementation-plan.md`](../av-cable-calculator-implementation-plan.md).

---

## 🚀 Compiler soi-même

**Il vous faut :** Rust 1.97+ (édition 2024). Pour la compilation de l'UI, aussi
[`trunk`](https://trunkrs.dev/) 0.22 et la cible `wasm32-unknown-unknown`.

```sh
# 🧪 Lancer la suite de tests (domaine, DTO, cœur applicatif, stockage de projet, feuilles de tirage, export, tests UI).
# La crate Tauri est exclue ici parce qu'elle embarque apps/desktop-ui/dist, qui n'est pas dans git.
cargo test --workspace --exclude cablepath-desktop-tauri

# 🎨 Compiler l'UI Leptos en WASM (build de démo navigateur)
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.0
cd apps/desktop-ui
trunk build --release        # sortie dans apps/desktop-ui/dist

# 📐 Tester le spike DXF avec une salle de bal synthétique
cd ../../spikes/cad-ingest-spike
cargo test
cargo run -- ../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf AV-CABLE-ROUTE
```

```sh
# 🪟 Compiler l'application de bureau et ses installeurs NSIS/MSI (requiert tauri-cli 2).
# dist/ doit exister d'abord : compiler l'UI avec la fonctionnalité tauri, puis l'enveloppe.
cargo install tauri-cli --locked --version "^2"
cd apps/desktop-ui
trunk build --release --no-default-features --features tauri --config Trunk.toml
cd ../desktop-tauri
cargo tauri build
```

Les fixtures de test synthétiques sont suivies dans git : les dessins DXF sous `fixtures/synthetic/dxf/` et les
fichiers de feuilles de tirage sous `crates/pullsheet/tests/fixtures/`. Les vrais dessins et feuilles restent hors de git.

Dans VS Code, `.vscode/tasks.json` propose ces commandes en tâches d'un clic.

---

## 🗂️ Carte du dépôt

```text
StageBay/
├─ 🧠 crates/domain/            calcul de longueur pur et déterministe (µm entiers, unités)
├─ 📐 crates/cad/               adaptateur plan DXF : géométrie pour l'affichage et les routes tracées (pur)
├─ 🔗 crates/app-dto/           le contrat entre le cœur et l'UI
├─ ⚙️ crates/app-core/          couche applicative : ProjectWorkspace, rapprochement, bibliothèque, inventaire, flux de feuille de tirage
├─ 💾 crates/project-store/     dossier de projet SQLite versionné (*.cablepath), 15 migrations
├─ 🧾 crates/pullsheet/         lecteur de feuille de tirage : CSV/TXT, Excel/OpenDocument, PDF texte (pur)
├─ 📦 crates/inventory/         liste de produits de parc de location → familles de câbles avec longueurs de stock (pur)
├─ 📤 crates/export/            export CSV, XLSX et PDF (pur, déterministe)
├─ 🏷️ crates/labels/            planches d'étiquettes de câble, champs, CSV (pur)
├─ 🔌 crates/signalflow/        appareils, liens, constats de limites en mètres (pur)
├─ ⏱️ crates/timing/            conduite : cues, horaire, cue en cours (pur)
├─ 🖥️ apps/desktop-ui/          UI Leptos 0.8 (CSR → WASM), libellés français et anglais, tests de rendu
├─ 🪟 apps/desktop-tauri/       enveloppe Tauri 2 (src-tauri) : commandes minces, installeurs
├─ 📐 spikes/cad-ingest-spike/  lecteur DXF hors ligne jetable (Phase 0, hors du workspace)
├─ 🧪 fixtures/synthetic/       dessins fabriqués avec réponses vérifiées à la main
├─ 🧪 scripts/                  aides au développement : générateurs de fixtures et e2e WebDriver (jamais livrés)
├─ 🎨 assets/                   ressources de marque
└─ 📚 docs/
   ├─ cablepath-av-claude-code-starter-brief.md   brief produit (source de vérité)
   ├─ av-cable-calculator-implementation-plan.md  plan d'implémentation
   ├─ roadmap.md                jalons et dépendances
   ├─ decisions/                ADR 0001–0008
   ├─ handoffs/                 rapport de statut de chaque worker
   ├─ format-support-matrix.md  ce qu'on peut lire, et notre degré de certitude
   ├─ screenshots/              captures synthétiques utilisées dans ce README
   └─ screens/                  captures du premier prototype
```

---

## 🤖 Comment c'est construit

StageBay est construit avec une équipe assistée par IA, sous un contrat strict :

- **GIDEON** (orchestrateur en chef) planifie, vérifie et intègre.
- **FORGE** implémente contre des tests de référence que GIDEON écrit en premier.
- **CRITIC** révise en lecture seule et dépose des constats.
- **ORACLE** (Haiku) recherche des sources et rapporte ce qu'il a pu et n'a pas pu confirmer.
- Chaque worker laisse un handoff dans [`docs/handoffs/`](../handoffs/), et chaque affirmation porte un statut :
  `VERIFIED`, `PARTIALLY VERIFIED`, `UNVERIFIED`, `BLOCKED`, `NOT RUN`…

L'IA aide à **écrire** le code. Elle n'est **jamais** une dépendance d'exécution de l'application que vous installez.
Les rôles sont dans [`AGENTS.md`](../../AGENTS.md), les modèles dans [`docs/model-registry.md`](../model-registry.md).

---

## ❓ FAQ

<details>
<summary><b>Va-t-elle deviner une longueur si le dessin est incomplet ?</b></summary>
<br>
Non. C'est tout le propos. Un segment non mesurable (une spline ou une entité non prise en charge aujourd'hui, un point de passage manquant demain) rend la
route entière <code>NON RÉSOLU</code>, avec un constat qui dit exactement pourquoi. L'approbation est bloquée tant qu'une
personne ne l'a pas résolu.
</details>

<details>
<summary><b>Lit-elle le DWG ?</b></summary>
<br>
Pas directement. Le DXF est ce qui marche aujourd'hui, exporté depuis votre outil de CAO ; l'import DXF n'est testé que sur des fichiers synthétiques R12 et R2018. Le DWG direct est
reporté jusqu'à ce que la question de licence soit tranchée. Voir <a href="../decisions/ADR-0001-cad-ingestion.md">ADR-0001</a>.
</details>

<details>
<summary><b>Peut-elle lire nos feuilles de tirage ?</b></summary>
<br>
Les classeurs CSV/TXT et Excel ou OpenDocument sont lus, toujours via un aperçu préparé et un diff. Les feuilles de tirage en PDF texte sont
expérimentales (<a href="../decisions/ADR-0006-pdf-pull-sheets.md">ADR-0006</a>) : testées sur des PDF synthétiques seulement. Les PDF scannés sont refusés. Les vrais fichiers clients n'ont pas été testés.
</details>

<details>
<summary><b>A-t-elle besoin d'Internet ?</b></summary>
<br>
Non. L'application installée ne fait aucun appel réseau : pas d'IA, pas de télémétrie, pas de serveur de licence. Vos dessins
ne quittent jamais votre machine.
</details>

<details>
<summary><b>Peut-on utiliser nos anciennes listes de câbles pour « l'entraîner » ?</b></summary>
<br>
Les listes historiques sont une preuve de comparaison. L'application peut montrer où un nouveau métré diffère d'un précédent
et vous aider à écrire une règle explicite, mais rien n'ajuste en silence une longueur calculée. La comparaison historique elle-même est encore prévue.
</details>

<details>
<summary><b>Mac ou Linux ?</b></summary>
<br>
Windows d'abord. Les anciennes étapes ont été testées sur un vrai PC (main @ 0492f6c : 380 tests de l'espace de travail et 210 tests UI réussis ; installeurs construits et application lancée sur des données synthétiques). Il n'y a pas de CI payante : les exécutions hébergées par GitHub sont désactivées (déclenchement manuel seulement). macOS est prévu mais NON EXÉCUTÉ et non pris en charge aujourd'hui. La façon gratuite de le vérifier est à la main sur un Mac que vous possédez : installer Rust, Trunk et `wasm-bindgen-cli 0.2.129`, lancer `cargo test --workspace --locked`, puis `cargo tauri build` (la config `.app`/`.dmg` est dans `tauri.macos.conf.json`). Détails : [docs/platforms.md](../platforms.md). Les dernières étapes n'ont pas encore été exécutées sous Windows.
</details>

## Crédits et références

Les licences ci-dessous viennent de GitHub ou des métadonnées des crates, lues le 2026-12-19. Ce n'est pas un avis juridique. Les dimensions des planches Avery dans `crates/labels` ne sont pas vérifiées sur une planche imprimée.

### Dépôts et logiciels de référence

Les recherches produit et interface s'inspirent notamment d'OfficeAV, d'I Miss My Cue, de QLab, Resolume, PlaybackPro, DaVinci Resolve, GearConnect, AutoCAD, Vectorworks, Companion, OBS Studio, Dante Controller, Ableton Live, Mixing Station, MadMapper, TouchDesigner et LED Wall Tool. Ces produits sont des références indépendantes ; aucune affiliation, approbation, compatibilité ou reprise de code n'est revendiquée.



| Dépôt | Licence | Usage |
|---|---|---|
| [samandrsn/ledwalltool](https://github.com/samandrsn/ledwalltool) | MIT (© 2026 Sam Anderson) | Idées seulement : modèle d'étiquettes de câble, logique des cases de planche, libellés des vérifications. Code Rust indépendant, aucun code copié (`crates/labels`). |
| [samandrsn/StreamingTimerSync](https://github.com/samandrsn/StreamingTimerSync) | MIT | Examiné, pas encore utilisé. Prévu pour le module chronométrage et synchro. |
| [larszu/cable-planner](https://github.com/larszu/cable-planner) | Propriétaire, tous droits réservés | Liste publique des fonctions seulement, comme étude de marché. Aucun code, ressource ni design utilisé. |
| [FedyaLight/align](https://github.com/FedyaLight/align) | GPL-3.0 | Examiné pour les idées seulement. Aucun code utilisé. |
| [GearConnect](https://gearconnect.ca/) | Application web propriétaire | Pages publiques d'accueil et de prix seulement. Aucune connexion, aucune extraction de données, aucune ressource. Idées de fonctions seulement. |
| [Dhi13man/avsync](https://github.com/Dhi13man/avsync), [HuxerUI/Lib-Media](https://github.com/HuxerUI/Lib-Media), [TristonYoder/macAdminTools](https://github.com/TristonYoder/macAdminTools) | MIT | Examinés, non utilisés. |
| [n1m21n/Infinite](https://github.com/n1m21n/Infinite), [BlazeWild/Hav-Cocap](https://github.com/BlazeWild/Hav-Cocap) | Autre / aucune trouvée | Examinés, non utilisés. Sans rapport avec le relevé de câbles. |
| [stingalleman/awesome-audiovisual](https://github.com/stingalleman/awesome-audiovisual), [awelist/awesome-audiovisual](https://github.com/awelist/awesome-audiovisual) | CC0 / aucune trouvée | Sources de liens seulement. Aucun texte copié. |

### Crates tierces

| Crate | Licence | Usage |
|---|---|---|
| calamine | MIT | lecture des feuilles Excel |
| [acadrust](https://github.com/hakanaktt/acadrust) 0.6.9 | MPL-2.0 | lecture des dessins DXF et DWG. Utilisé sans modification comme dépendance ; son code source reste disponible à ce lien |
| pdf-extract | MIT | lecture des feuilles PDF texte |
| dxf | MIT | lecture des dessins DXF |
| rust_xlsxwriter | MIT OR Apache-2.0 | écriture des exports Excel |
| rusqlite | MIT | fichiers de projet |
| zip | MIT | archives et tests |
| leptos | MIT | interface |
| tauri | Apache-2.0 OR MIT | coque de bureau |
| serde, serde_json, uuid, wasm-bindgen | MIT OR Apache-2.0 | données et liaison |

Avis de droit d'auteur conservé pour ledwalltool : Copyright (c) 2026 Sam Anderson, licence MIT.

---

<div align="center">

**🎚️ Mesurer deux fois. Tirer une seule. Tout expliquer.**

<sub>StageBay · ex-CablePath AV · nom de code <i>Waypoint</i> · fait à Montréal 🍁</sub>

</div>
