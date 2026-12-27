<!-- ░░ HEADER ░░ -->
<div align="center">
  <img src="docs/readme/wave-haut.svg" width="100%" />

  <h1>Kairo</h1>
  <p><strong>Tracker de jeux gratuit et open source pour Windows — 14 jeux, dont League of Legends, VALORANT, TFT et CS2</strong></p>

  <img src="docs/readme/texte.svg" alt="Kairo" />

  <br/><br/>

  <p>
    <a href="https://kairo.ethone.dev">
      <img src="docs/readme/badge-1.svg" alt="Site de Kairo" />
    </a>
    <a href="https://github.com/Rub19/kairo/releases/latest/download/Kairo-Setup.exe">
      <img src="docs/readme/badge-2.svg" alt="Télécharger Kairo" />
    </a>
    <a href="https://github.com/Rub19/kairo/releases">
      <img src="docs/readme/badge-3.svg" alt="Releases" />
    </a>
    <img src="docs/readme/badge-4.svg" alt="Rust et Slint" />
  </p>

  <p>
    <img src="docs/readme/stack.svg" alt="Stack" />
  </p>
</div>

<br/>

## Aperçu

<div align="center">
  <img src="docs/readme/equipement.jpg" alt="Équipement VALORANT dans Kairo" width="860" />
</div>

<br/>

<div align="center">
  <img src="docs/readme/augments.jpg" alt="Tier des augments en jeu" width="560" />
  <img src="docs/readme/minuteurs.jpg" alt="Minuteurs en jeu" width="240" />
</div>

<br/>

## Téléchargement

- **Site officiel : [kairo.ethone.dev](https://kairo.ethone.dev)**
- **[Kairo pour Windows (installeur x64)](https://github.com/Rub19/kairo/releases/latest/download/Kairo-Setup.exe)** · [Toutes les versions](https://github.com/Rub19/kairo/releases)

> L'installeur n'est pas signé : Windows SmartScreen peut afficher « Windows a protégé votre ordinateur ». Clique sur **Informations complémentaires → Exécuter quand même**.

<br/>

## Fonctionnalités

| Domaine | Détails |
| :--- | :--- |
| **Profil &amp; Historique** | Rangs, historique détaillé avec badges, page dédiée par partie (notes, courbe CS / or / XP, carte de partage) et champions joués |
| **Tier list &amp; Builds méta** | Runes, objets, ordre des compétences et counters via OP.GG (Faille de l'invocateur et ARAM) |
| **Partie en cours &amp; Import** | Rang, winrate et mains dès la sélection des champions ; import automatique des runes, sorts et item set |
| **Overlays en jeu** | Timers et alertes d'objectifs, ordre des compétences, benchmark de lane, valeur des objets et stats *(mode fenêtré sans bordure requis)* |
| **VALORANT** | Rang d'acte et peak rank, historique (ACS, ADR, HS%, first kills), page de match par manche, rangs en sélection d'agents *(les profils masqués restent masqués)* |
| **Autres jeux** | TFT, Counter-Strike 2, Deadlock, Fortnite, Apex Legends, Marvel Rivals, PUBG, Dota 2, Rocket League, échecs, TETR.IO et Slay the Spire 2 |
| **Mises à jour** | Elles s'installent toutes seules |
| **Personnalisation** | Avatar au choix parmi la bibliothèque ETHONE ou image locale |

<br/>

## Comment ça marche

Aucune clé API Riot n'est nécessaire : l'application communique directement avec les clients locaux installés sur ton PC.

- **Client LoL (LCU)** : profils, historique, rangs, sélection des champions, import des runes / sorts / item sets.
- **Live Client Data API (`127.0.0.1:2999`)** : overlays temps réel en partie.
- **OP.GG** : tier lists et builds méta.
- **Data Dragon / CommunityDragon** : images et données statiques.
- **Client Riot local (VALORANT)** : profil, rangs, historique et partie en cours ; assets via `valorant-api.com`.

<br/>

## Développement

Le code actuel est dans le dossier `native` de la branche [`refonte-lol`](https://github.com/Rub19/kairo/tree/refonte-lol), en Rust avec Slint.

```powershell
git clone -b refonte-lol https://github.com/Rub19/kairo
cd kairo/native
cargo test
cargo run
```

La liste de ce qui reste à faire est dans [`RESTE-A-FAIRE.md`](https://github.com/Rub19/kairo/blob/refonte-lol/docs/RESTE-A-FAIRE.md).

---

*Kairo n'est pas approuvé par Riot Games et ne reflète pas les opinions de Riot Games ni de quiconque officiellement impliqué dans la production ou la gestion des propriétés de Riot Games. League of Legends, VALORANT et Teamfight Tactics sont des marques de Riot Games, Inc.*

## Schéma des données

```mermaid
flowchart LR
    L[Client LoL<br/>LCU] --> K((Kairo))
    G[Live Client Data<br/>127.0.0.1:2999] --> K
    V[Client Riot<br/>VALORANT] --> K
    O[OP.GG] --> K
    D[Data Dragon<br/>CommunityDragon] --> K
    K --> P[Profil et historique]
    K --> Ov[Overlays en jeu]
```

<br/>

<!-- ░░ FOOTER ░░ -->
<div align="center">
  <br/>
  <img src="docs/readme/wave-bas.svg" width="100%" />
</div>
