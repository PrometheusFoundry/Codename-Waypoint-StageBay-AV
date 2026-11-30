<div align="center">

[![English](https://img.shields.io/badge/🌐_English-4B5563?style=for-the-badge)](README.md)
[![Français](https://img.shields.io/badge/🌐_Français-0055A4?style=for-the-badge)](README.fr.md)

# 🎛️ CablePath AV

### *Chaque mètre de câble, expliqué.*

**Transformez vos plans AV et vos feuilles de tirage en un relevé de câbles que vous pouvez défendre :<br>
des parcours mesurés sur le plan, une liste de câbles claire pour l'équipe, et un justificatif pour chaque longueur.**

[![Rust](https://img.shields.io/badge/Rust-2024_edition-000000?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Leptos](https://img.shields.io/badge/UI-Leptos_0.8-EF3939?style=for-the-badge)](https://leptos.dev/)
[![Tauri](https://img.shields.io/badge/Shell-Tauri_2-24C8D8?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![WebAssembly](https://img.shields.io/badge/WASM-654FF0?style=for-the-badge&logo=webassembly&logoColor=white)](https://webassembly.org/)

[![Hors ligne](https://img.shields.io/badge/exécution-100%25_hors_ligne-2EA44F?style=for-the-badge)](#-les-règles-quon-ne-brise-pas)
[![Aucun nuage](https://img.shields.io/badge/appels_infonuagiques-zéro-2EA44F?style=for-the-badge&logo=icloud&logoColor=white)](#-les-règles-quon-ne-brise-pas)
[![Windows d'abord](https://img.shields.io/badge/plateforme-Windows_d'abord-0078D6?style=for-the-badge&logo=windows&logoColor=white)](docs/decisions/ADR-0002-desktop-stack.md)
[![Statut](https://img.shields.io/badge/statut-prototype_·_données_synthétiques-F59E0B?style=for-the-badge)](#-où-on-en-est)

<sub>Conçu par un directeur technique AV du Palais des congrès de Montréal, pour les équipes qui veulent une raison derrière chaque chiffre.</sub>

</div>

---

## 📑 Table des matières

- [🎬 Le concept](#-le-concept)
- [🧾 Une longueur avec ses justificatifs](#-une-longueur-avec-ses-justificatifs)
- [🖥️ À quoi ça ressemble aujourd'hui](#️-à-quoi-ça-ressemble-aujourdhui)
- [🧭 En un coup d'œil](#-en-un-coup-dœil)
- [🛠️ Fonctionnalités : livrées ou sur l'établi](#️-fonctionnalités--livrées-ou-sur-létabli)
- [🧱 Architecture](#-architecture)
- [📜 Les règles qu'on ne brise pas](#-les-règles-quon-ne-brise-pas)
- [📍 Où on en est](#-où-on-en-est)
- [🗺️ Feuille de route](#️-feuille-de-route)
- [🚀 Le compiler soi-même](#-le-compiler-soi-même)
- [🗂️ Plan du dépôt](#️-plan-du-dépôt)
- [🤖 Comment il est construit](#-comment-il-est-construit)
- [❓ FAQ](#-faq)

---

## 🎬 Le concept

Imaginez le jour du montage. Une salle de bal, trois salles, quarante descentes de haut-parleurs, un rack dans le coin du fond.
Quelqu'un demande : *« Pourquoi ce parcours fait 30 mètres et pas 25 ? »*

D'habitude, la réponse, c'est un haussement d'épaules, un chiffrier que personne d'autre ne comprend, et l'instinct d'un technicien.
**La réponse de CablePath AV, c'est une ventilation :**

> Le parcours fait **18,4 m** mesurés sur le plan, plus une **montée verticale de 6 m** et **1,5 m** de
> mou approuvé. Ça donne **25,9 m** requis, donc on tire un câble de stock de **30 m** du catalogue
> `CAT-2026-01`. Chaque chiffre renvoie à l'entité du plan ou à la règle approuvée d'où il vient.

Et quand rien ne permet d'établir une longueur ? L'application **ne devine pas**. Elle affiche
**`NON RÉSOLU`** en grosses lettres rouges, explique pourquoi, et bloque l'approbation jusqu'à ce qu'une personne corrige le problème.

C'est toute la philosophie : **déterministe, traçable, révisable, hors ligne.**

---

## 🧾 Une longueur avec ses justificatifs

Chaque longueur calculée est une pile de contributions nommées. Rien ne se cache dans un facteur de correction.

```text
Parcours R-001                                source                    longueur
──────────────────────────────────────────────────────────────────────────────────
  segment S1                                  synthetic.dxf#S1           12.400 m
  segment S2                                  synthetic.dxf#S2            6.000 m
                                                       parcours mesuré   18.400 m
  + montée verticale                          VerticalTransition r1       6.000 m
  + mou                                       Slack r1                    1.500 m
                                                       longueur requise  25.900 m
  ➜ stock choisi                              catalogue CAT-2026-01      30.000 m
```

<sub>Chiffres tirés de la donnée d'essai synthétique `R-001` des tests du moteur de calcul.</sub>

Sous le capot :

- 📏 **Les longueurs sont des micromètres entiers**, pas des nombres à virgule flottante. Aucune dérive d'arrondi, aucune surprise du genre `0.1 + 0.2`.
- 📐 **L'impérial est l'affichage principal de l'équipe :** pieds et pouces au 1/16 po, arrondi vers le haut. Le métrique est pris en charge partout ([ADR-0004](docs/decisions/ADR-0004-measurement-service.md)).
- 🧮 **Les unités sont explicites.** Un plan sans unités déclarées n'est pas traité en douce comme s'il était en millimètres.
- ✅ **Une règle ne compte que si elle est approuvée.** Une règle de mou sans approbateur ni date est exclue et signalée. Le mou est un pourcentage, avec un minimum et un maximum par famille de câble, et il doit être approuvé ([ADR-0003](docs/decisions/ADR-0003-slack-percent-and-cable-joins.md)).
- 🧷 **Chaque contribution porte une référence de source**, pour qu'un réviseur puisse remonter jusqu'à la preuve.

---

## 🖥️ À quoi ça ressemble aujourd'hui

L'espace de travail actuel, capturé dans une vraie fenêtre Tauri sous Linux, avec des fichiers synthétiques seulement.

<table>
<tr>
<td width="50%" align="center"><b>📐 Vue du plan et traçage des parcours</b></td>
<td width="50%" align="center"><b>🧾 Relevé et rapprochement de la feuille de tirage</b></td>
</tr>
<tr>
<td><img src="docs/screenshots/plan-workspace-synthetic.png" alt="Plans : DXF synthétique avec chemin de câbles en arc, câble C-001 tracé le long d'un arc mesuré, parcours commun PC-01, détails du parcours avec la longueur NON RÉSOLU tant qu'aucun type de câble n'est choisi, tableau du relevé en dessous"></td>
<td><img src="docs/screenshots/takeoff-reconciliation-synthetic.png" alt="Takeoff : cinq câbles issus d'une feuille de tirage PDF synthétique, rapprochement qui liste les lignes sans parcours tracé et MON-09 sans destination"></td>
</tr>
<tr>
<td>Un parcours tracé sur le plan et mesuré en pi-po (arc compris), réutilisé par le parcours commun <code>PC-01</code>. Pas encore de type de câble, donc le total reste <b>NON RÉSOLU</b>.</td>
<td>Une feuille de tirage appliquée après révision. Le rapprochement signale ce qui ne concorde pas (pas encore de parcours, une destination manquante) et ne modifie rien de lui-même.</td>
</tr>
</table>

<details>
<summary><b>Plus d'écrans</b></summary>
<br>
<img src="docs/screenshots/pullsheet-review-synthetic.png" alt="Révision d'une feuille de tirage PDF synthétique de deux pages : ligne d'en-tête, correspondance des colonnes avec des valeurs d'exemple, problèmes nommés par page, lignes à ajouter, Appliquer et Annuler">
<br><sub>Révision d'une feuille de tirage (PDF synthétique) : ligne d'en-tête, correspondance des colonnes, problèmes nommés par page, puis Appliquer.</sub>
<br><br>
Écrans précédents :
<a href="docs/screenshots/command-center-synthetic.png">centre de commande</a> et
<a href="docs/screenshots/plan-tracing-synthetic.png">premier traçage sur plan</a> (2026-11-17), et le premier prototype,
<a href="docs/screens/ui-resolved.png">parcours résolu R-001</a> et
<a href="docs/screens/ui-unresolved.png">parcours non résolu R-002</a>.
</details>

---

## 🧭 En un coup d'œil

| | |
|---|---|
| 🎯 **Quoi** | Application de bureau locale d'abord, pour les relevés de parcours de câbles AV et les listes de câbles |
| 👷 **Pour qui** | Concepteurs de systèmes AV, directeurs techniques, équipes de production, et la personne qui signe le relevé |
| 📥 **Entrées** | Plans DXF (import, vue du plan, traçage des parcours). Feuilles de tirage en CSV/TXT, Excel/OpenDocument et PDF texte (expérimental). CSV de stock du fournisseur de location. CSV de bibliothèque de câbles. Les plans DWG et PDF ne sont pas encore pris en charge |
| 📤 **Sorties** | Liste de câbles et relevé des parcours exportés en CSV, XLSX et PDF, dans les unités du projet. Les révisions figées et approuvées sont prévues |
| 🦀 **Technologies** | Rust partout : crates de domaine et d'adaptateurs purs, interface Leptos compilée en WASM, coquille de bureau Tauri 2 |
| 🔌 **Réseau** | Aucun à l'exécution. Pas d'IA hébergée, pas de télémétrie, pas de compte, pas de clé d'API |
| 🧪 **Données dans ce dépôt** | Données d'essai synthétiques seulement. Les vrais plans et feuilles de tirage des clients ne vont jamais dans git |

---

## 🛠️ Fonctionnalités : livrées ou sur l'établi

Des étiquettes honnêtes, rien d'autre. « Livrée » veut dire tests automatisés et exécutions infonuagiques sur des données synthétiques. Rien n'est affirmé au-delà.

| | Fonctionnalité | Statut |
|---|---|---|
| 🧮 | Moteur de calcul déterministe : segments, transitions verticales, mou, mesure avant stock, µm entiers | ✅ Livrée · 476 tests de l'espace de travail réussis |
| 📦 | Choix de la longueur de stock dans un catalogue versionné, plus import du stock du fournisseur de location | ✅ Livrée · données synthétiques |
| 🚩 | Constats (les erreurs bloquent, les avertissements expliquent) ; une longueur non résolue reste non résolue | ✅ Livrée |
| 🧷 | Provenance sur chaque contribution (réf. de source, ID de règle, révision du catalogue) | ✅ Livrée |
| 📐 | Import DXF dans l'application, vue du plan, traçage des parcours sur le plan | ✅ Livrée · DXF synthétique |
| 📏 | Arcs (bulge) mesurés, points libres, confirmation des unités du plan et étalonnage (*Étalonner*) | ✅ Livrée · DXF synthétique |
| ✏️ | Modification des parcours : retracer, glisser, insérer et supprimer des poignées | ✅ Livrée · données synthétiques |
| 🔗 | Parcours communs (`PC-nn`) réutilisés par plusieurs câbles | ✅ Livrée · données synthétiques |
| 📚 | Bibliothèque de câbles : vos propres types et longueurs, archivage, historique, import/export CSV | ✅ Livrée · données synthétiques |
| 💾 | Stockage du projet : dossier `*.cablepath`, SQLite, migrations 1 à 12, sauvegarde avant migration, enregistrer/rouvrir, annuler | ✅ Livrée · données synthétiques |
| 🧾 | Feuilles de tirage : aperçu préparé et comparaison avant d'appliquer, choix de l'en-tête, correspondance manuelle des colonnes, lecture enregistrée par gabarit | ✅ Livrée · CSV/TXT, XLSX/XLS/ODS (ADR-0005) |
| 🔗 | Liens feuille de tirage ↔ parcours, constats de rapprochement (extrémité manquante, écart de quantité, aucun parcours) | ✅ Livrée · données synthétiques |
| ✍️ | Modifications manuelles conservées à côté des valeurs d'origine, avec un historique en ajout seulement | ✅ Livrée · données synthétiques |
| 📄 | Feuilles de tirage en PDF texte | 🧪 Expérimental (ADR-0006). Les numérisations sont refusées. Aucun vrai PDF client testé |
| 📤 | Exports : CSV, XLSX, PDF dans les unités du projet | ✅ Livrée · données synthétiques. Export des valeurs modifiées NOT RUN (non exécuté) |
| 🖥️ | Interface de bureau en français : tableau de bord, projets, plans, takeoff, bibliothèque, rapports, réglages | ✅ Livrée · données synthétiques |
| 🪟 | Coquille Tauri 2 avec environ 58 commandes minces au-dessus du cœur applicatif | ✅ Livrée · vérifiée dans une vraie fenêtre Linux. Exécution Windows des dernières étapes NOT RUN (non exécutée) |
| 🕰️ | Révisions de relevé immuables et processus d'approbation | 📋 Prévue |
| 📜 | Affichage de l'historique des modifications dans l'interface | 📋 Prévue |
| 📄 | Plans PDF (import, étalonnage, traçage) | 📋 Prévue |
| 🧱 | Lecture directe des DWG | ⛔ Reportée ([ADR-0001](docs/decisions/ADR-0001-cad-ingestion.md), toujours proposée) |
| 📈 | Comparaison avec les listes historiques (preuve seulement, ne change jamais une longueur) | 📋 Prévue |
| 🎛️ | Takeoff en direct (spécification de refonte §10) | 📋 Prévue · prochaine étape |
| 🔒 | Acceptation sur un vrai plan AutoCAD et une vraie feuille de tirage | ⛔ Bloquée : il faut un échantillon autorisé et assaini |
| 🏟️ | Ensembles de règles et de catalogues partagés par lieu, pour les équipes de plusieurs DT | 💡 Proposée |

---

## 🧱 Architecture

Des couches propres, une seule direction de dépendance. Les maths ne savent même pas qu'une interface, une base de données ou un format de fichier existe.

```mermaid
flowchart LR
    subgraph Inputs["📥 Entrées"]
        DXF["Plans DXF"]
        PDFD["Plans PDF"]
        PULL["Feuilles de tirage<br/>CSV · XLSX · PDF texte"]
        STOCK["CSV de stock de location<br/>CSV de bibliothèque"]
    end

    subgraph Adapters["🔌 Adaptateurs"]
        CAD["crates/cad<br/>adaptateur de plans DXF"]
        PS["crates/pullsheet<br/>lecteur de feuilles de tirage"]
        INV["crates/inventory<br/>familles de stock"]
        EXP["crates/export<br/>CSV · XLSX · PDF"]
        DB[("crates/project-store<br/>SQLite *.cablepath")]
    end

    subgraph Core["🧠 Cœur"]
        APP["crates/app-core<br/>couche applicative"]
        DOM["crates/domain<br/>calcul pur, µm entiers"]
        DTO["crates/app-dto<br/>contrat de l'interface"]
    end

    subgraph Desktop["🖥️ Bureau"]
        UI["apps/desktop-ui<br/>Leptos → WASM"]
        SHELL["Coquille Tauri 2"]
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

<sub>🟩 livré (données synthétiques, testé) · ⬜ pointillé = prévu. Les plans PDF sont la seule entrée prévue.</sub>

Pourquoi ces technologies ? Tout est dans l'[ADR-0002](docs/decisions/ADR-0002-desktop-stack.md) : un petit installateur,
un cœur en Rust qui réutilise le prototype DXF éprouvé, et des types d'interface partagés avec le cœur (`app-dto`) pour que l'écran
ne puisse pas s'écarter des maths. La stratégie CAO
(DXF R2000+ d'abord, DWG direct reporté) est dans l'[ADR-0001](docs/decisions/ADR-0001-cad-ingestion.md), toujours marquée comme proposée.
Les chiffriers et les feuilles de tirage en PDF sont couverts par l'[ADR-0005](docs/decisions/ADR-0005-xlsx-pull-sheets.md) et l'[ADR-0006](docs/decisions/ADR-0006-pdf-pull-sheets.md).

---

## 📜 Les règles qu'on ne brise pas

Ce sont les non-négociables. Ils sont dans [`CLAUDE.md`](CLAUDE.md) et appliqués en révision.

| | Règle |
|---|---|
| 🛜 | **Fonctionne hors ligne.** Pas d'IA hébergée, de service infonuagique, d'API payante, de télémétrie ni d'appel réseau obligatoire. Jamais. |
| 🎲 | **Aucune devinette.** Sans preuve, une longueur reste `NON RÉSOLU`. Une longueur n'est jamais inventée ni remplie en douce. |
| 🧾 | **Chaque résultat est traçable :** unités, méthode, sources, versions des règles et du catalogue, version du moteur, historique des dérogations. |
| ✍️ | **Des humains révisent avant l'approbation.** Relevé modifiable, puis révision figée, puis export. L'étape de révision figée est encore prévue. |
| 🗄️ | **Les originaux sont sacrés.** Les valeurs brutes lues sont conservées ; les imports sont préparés, transactionnels, répétables et comparés. |
| 📚 | **L'historique est une preuve, pas un modèle.** Les anciennes listes de câbles peuvent être comparées, jamais utilisées pour changer des longueurs en douce. |
| 🧱 | **Domaine pur.** Les calculs ne dépendent ni de l'interface, ni du stockage, ni des lecteurs de fichiers. Les formats vivent derrière des adaptateurs. |

---

## 📍 Où on en est

> **En bref :** le moteur de calcul, le stockage du projet, le traçage DXF, les bibliothèques, les exports et les feuilles de tirage sont
> livrés et testés sur des données synthétiques. Les révisions et l'approbation viennent ensuite. Les vrais fichiers clients sont toujours bloqués.

- 🧠 **Moteur de calcul :** Rust pur, micromètres entiers, mesure avant stock. Les sommes au-delà de 2^53 µm sont refusées, jamais arrondies.
- 📐 **Vue du plan et traçage :** import DXF dans l'application, parcours tracés sur le plan, arcs mesurés, confirmation des unités et étalonnage. Démontré sur des DXF synthétiques seulement.
- 💾 **Stockage du projet :** dossier `*.cablepath` avec SQLite, migrations 1 à 12, une sauvegarde avant toute migration, enregistrer, rouvrir et annuler.
- 📚 **Bibliothèques et stock :** bibliothèque de câbles avec import et export CSV, et import du stock du fournisseur de location.
- 🧾 **Feuilles de tirage :** lecture préparée avec comparaison avant d'appliquer, correspondance des colonnes, constats de rapprochement, et modifications manuelles conservées à côté des valeurs d'origine.
- 📤 **Exports :** CSV, XLSX et PDF dans les unités du projet. Les feuilles de tirage en PDF sont expérimentales.
- 🧪 **Vérifications :** `cargo test --workspace --exclude cablepath-desktop-tauri` donne 476 réussis, 0 échec (2026-11-28, Linux infonuagique). Les derniers rapports de passation font aussi état de clippy, d'une compilation wasm32 et d'une vraie fenêtre Tauri pilotée sous Linux avec des entrées synthétiques.
- ⚠️ **Non exécuté :** les dernières étapes sous Windows (NOT RUN). Tout vrai fichier client (NOT RUN).
- 📋 **Encore ouvert :** révisions immuables et approbation, affichage de l'historique des modifications, plans PDF, DWG, comparaison historique, takeoff en direct (spécification de refonte §10).
- ⛔ **Blocage :** l'acceptation réelle exige un plan et une feuille de tirage d'exemple, autorisés et assainis, sur le PC. Rien venant d'un client n'est jamais versionné.

Tout ici roule sur des **données synthétiques**. Aucun vrai plan de lieu ou de client n'a encore été importé,
et on n'affirme la prise en charge de rien qu'on n'a pas démontré. Les preuves de chaque étape sont dans les
[rapports de passation](docs/handoffs/), par exemple [lecture des feuilles de tirage PDF](docs/handoffs/gideon-pullsheet-pdf-2026-11-28.md)
et [modification des parcours](docs/handoffs/gideon-route-editing-2026-11-25.md).

---

## 🗺️ Feuille de route

La suite, dans l'ordre des dépendances :

1. **Révisions et approbation :** révisions de relevé immuables, une révision figée qu'une personne approuve, et l'export du résultat approuvé.
2. **Historique des modifications dans l'interface :** afficher la trace des dérogations que le stockage conserve déjà.
3. **Takeoff en direct** (spécification de refonte §10) et les jalons restants.
4. **Plus tard :** plans PDF, DWG direct (seulement après la décision sur les licences), comparaison avec les listes historiques, exécution Windows des dernières étapes, et acceptation sur de vrais échantillons.

Le plan jalon par jalon, avec dépendances, preuves et blocages, est dans
[`docs/roadmap.md`](docs/roadmap.md). Ses propres étiquettes de statut sont plus anciennes que ce résumé ; consultez donc les
rapports de passation pour les preuves les plus récentes. Le plan d'origine est
[`docs/av-cable-calculator-implementation-plan.md`](docs/av-cable-calculator-implementation-plan.md).

---

## 🚀 Le compiler soi-même

**Il vous faut :** Rust 1.97+ (édition 2024). Pour compiler l'interface, aussi
[`trunk`](https://trunkrs.dev/) 0.22 et la cible `wasm32-unknown-unknown`.

```sh
# 🧪 Lancer la suite de tests (domaine, DTO, cœur applicatif, stockage du projet, feuilles de tirage, export, tests de l'interface).
# La crate Tauri est exclue ici parce qu'elle intègre apps/desktop-ui/dist, qui n'est pas dans git.
cargo test --workspace --exclude cablepath-desktop-tauri

# 🎨 Compiler l'interface Leptos en WASM (version de démonstration pour navigateur)
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.0
cd apps/desktop-ui
trunk build --release        # résultat dans apps/desktop-ui/dist

# 📐 Essayer le prototype DXF avec une salle de bal synthétique
cd ../../spikes/cad-ingest-spike
cargo test
cargo run -- ../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf AV-CABLE-ROUTE
```

```sh
# 🪟 Compiler l'application de bureau et ses installateurs NSIS/MSI (exige tauri-cli 2).
# dist/ doit exister d'abord : compilez l'interface avec la fonctionnalité tauri, puis la coquille.
cargo install tauri-cli --locked --version "^2"
cd apps/desktop-ui
trunk build --release --no-default-features --features tauri --config Trunk.toml
cd ../desktop-tauri
cargo tauri build
```

Les données d'essai synthétiques sont suivies dans git : les plans DXF sous `fixtures/synthetic/dxf/` et les
fichiers de feuilles de tirage sous `crates/pullsheet/tests/fixtures/`. Les vrais plans et feuilles restent hors de git.

Dans VS Code, `.vscode/tasks.json` propose tout ça en tâches à un clic.

---

## 🗂️ Plan du dépôt

```text
CablePath-AV/
├─ 🧠 crates/domain/            calcul de longueur pur et déterministe (µm entiers, unités)
├─ 📐 crates/cad/               adaptateur de plans DXF : géométrie pour l'affichage et parcours tracés (pur)
├─ 🔗 crates/app-dto/           le contrat entre le cœur et l'interface
├─ ⚙️ crates/app-core/          couche applicative : ProjectWorkspace, rapprochement, bibliothèque, inventaire, flux des feuilles de tirage
├─ 💾 crates/project-store/     dossier de projet SQLite versionné (*.cablepath), 12 migrations
├─ 🧾 crates/pullsheet/         lecteur de feuilles de tirage : CSV/TXT, Excel/OpenDocument, PDF texte (pur)
├─ 📦 crates/inventory/         liste de produits du fournisseur de location → familles de câbles avec longueurs de stock (pur)
├─ 📤 crates/export/            export CSV, XLSX et PDF (pur, déterministe)
├─ 🖥️ apps/desktop-ui/          interface Leptos 0.8 (CSR → WASM), libellés en français, tests de rendu
├─ 🪟 apps/desktop-tauri/       coquille Tauri 2 (src-tauri) : commandes minces, installateurs
├─ 📐 spikes/cad-ingest-spike/  lecteur DXF hors ligne jetable (Phase 0, hors de l'espace de travail)
├─ 🧪 fixtures/synthetic/       plans fabriqués avec des réponses vérifiées à la main
├─ 🧪 scripts/                  outils de développement : générateurs de données d'essai et e2e WebDriver (jamais livrés)
├─ 🎨 assets/                   éléments de marque
└─ 📚 docs/
   ├─ cablepath-av-claude-code-starter-brief.md   cahier des charges du produit (source de vérité)
   ├─ av-cable-calculator-implementation-plan.md  plan de mise en œuvre
   ├─ roadmap.md                jalons et dépendances
   ├─ decisions/                ADR 0001 à 0006
   ├─ handoffs/                 le rapport de statut de chaque intervenant
   ├─ format-support-matrix.md  ce qu'on sait lire, et à quel point on en est sûr
   ├─ screenshots/              captures synthétiques utilisées dans ce README
   └─ screens/                  captures du premier prototype
```

---

## 🤖 Comment il est construit

CablePath AV est construit avec une équipe assistée par IA, sous un contrat strict :

- **GIDEON** (orchestrateur principal) planifie, vérifie et intègre.
- **FORGE** implémente en fonction des tests de référence que GIDEON écrit d'abord.
- **CRITIC** révise en lecture seule et consigne ses constats.
- **ORACLE** (Haiku) recherche les sources et rapporte ce qu'il a pu confirmer ou non.
- Chaque intervenant laisse un rapport de passation dans [`docs/handoffs/`](docs/handoffs/), et chaque affirmation porte un statut :
  `VERIFIED`, `PARTIALLY VERIFIED`, `UNVERIFIED`, `BLOCKED`, `NOT RUN`…

L'IA aide à **écrire** le code. Elle n'est **jamais** une dépendance d'exécution de l'application que vous installez.
Les rôles sont dans [`AGENTS.md`](AGENTS.md), les modèles dans [`docs/model-registry.md`](docs/model-registry.md).

---

## ❓ FAQ

<details>
<summary><b>Va-t-il deviner une longueur si le plan est incomplet ?</b></summary>
<br>
Non. C'est justement le but. Un segment impossible à mesurer (une spline ou une entité non prise en charge aujourd'hui, un point de passage manquant demain) rend
tout le parcours <code>NON RÉSOLU</code>, avec un constat qui explique exactement pourquoi. L'approbation est bloquée jusqu'à ce
qu'une personne le résolve.
</details>

<details>
<summary><b>Est-ce qu'il lit les DWG ?</b></summary>
<br>
Pas directement. Ce qui fonctionne aujourd'hui, c'est le DXF exporté de votre outil de CAO ; l'import DXF n'est testé que sur des fichiers synthétiques R12 et R2018. Le DWG direct est
reporté jusqu'à ce que la question des licences soit réglée. Voir l'<a href="docs/decisions/ADR-0001-cad-ingestion.md">ADR-0001</a>.
</details>

<details>
<summary><b>Peut-il lire nos feuilles de tirage ?</b></summary>
<br>
Les CSV/TXT et les classeurs Excel ou OpenDocument sont lus, toujours en passant par un aperçu préparé et une comparaison. Les feuilles de tirage en PDF texte sont
expérimentales (<a href="docs/decisions/ADR-0006-pdf-pull-sheets.md">ADR-0006</a>) : testées sur des PDF synthétiques seulement. Les PDF numérisés sont refusés. Aucun vrai fichier client n'a été testé.
</details>

<details>
<summary><b>Faut-il Internet ?</b></summary>
<br>
Non. L'application installée ne fait aucun appel réseau : pas d'IA, pas de télémétrie, pas de serveur de licences. Vos plans
ne quittent jamais votre machine.
</details>

<details>
<summary><b>Peut-on utiliser nos anciennes listes de câbles pour lui « apprendre » ?</b></summary>
<br>
Les listes historiques sont des éléments de comparaison. L'application peut montrer où un nouveau relevé diffère d'un ancien
et vous aider à écrire une règle explicite, mais rien n'ajuste une longueur calculée en douce. La comparaison historique elle-même est encore prévue.
</details>

<details>
<summary><b>Mac ou Linux ?</b></summary>
<br>
Windows d'abord. Les tests automatisés et les vérifications infonuagiques roulent sous Linux, mais les dernières étapes n'ont pas encore été exécutées sous Windows ;
on n'affirme donc pas la prise en charge de Windows pour celles-ci, et on n'affirme aucune prise en charge de Mac.
</details>

---

<div align="center">

**🎚️ Mesurer deux fois. Tirer une fois. Tout expliquer.**

<sub>CablePath AV · nom de code <i>Waypoint</i> · fait à Montréal 🍁</sub>

</div>
