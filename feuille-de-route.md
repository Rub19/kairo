# Feuille de route de Kairo

Journal des modifications et liste des tâches à faire sur Kairo (`Rub19/kairo`, branche `refonte-lol`).
Dernière mise à jour : 2 janvier 2027.

## Journal des modifications

### 2 janvier 2027 (lot 22 — 0.10.5 : icône des serveurs Minecraft)

- Statut Discord : les icônes de serveurs Minecraft viennent d'un service plus fiable (`discord.rs`).

### 2 janvier 2027 (lot 21 — 0.10.4 : partie VALORANT sur le téléphone, statut Discord)

- **Téléphone** : la partie VALORANT en direct s'affiche sur la même page que League (`telephone.rs`, `site/telephone.js`). Les pseudos cachés ne sont pas envoyés.
- **Discord** : le statut suit la vraie partie et laisse la place à celui du jeu quand Kairo n'a rien de plus. Mode et score pour League, VALORANT, Counter-Strike 2 et Rocket League ; mode pour TFT (`discord.rs`, `jeu_lance.rs`).
- À vérifier en vrai : une partie VALORANT suivie depuis le téléphone, et le statut Discord pendant une partie.

### 2 janvier 2027 (lot 20 — 0.10.3 : Minecraft et son classement PvP, osu!, World of Tanks, World of Warcraft, démarrage plus léger)

- Minecraft : stats lues dans les mondes solo, tiers de mctiers.net et subtiers.net, page de classement.
- osu!, World of Tanks et World of Warcraft : plus de stats, grâce aux relais du site.
- Démarrage : les données de League ne se chargent que pour League et TFT, le pilote graphique reste ouvert pendant le lancement. La mémoire au repos n'a pas baissé.
- À vérifier avec un vrai joueur : les clés Mythique+ de World of Warcraft.

### 2 janvier 2027 (lot 19 — 0.10.2 : téléphone, duo, achats, lineups, ARAM du chaos)

- **Téléphone** : accepter une partie League ou TFT depuis une page web reliée par un code à scanner (`native/src/telephone.rs`, `site/telephone.js`, `site/public/tel.html`).
- **Trouver un duo** : annonces de 30 minutes pour League, TFT et VALORANT, sans texte libre, avec signalement (`native/src/duo.rs`, `site/duo.js`).
- **Achats VALORANT** et **lineups** par carte et agent (`achats.rs`, `lineups.rs`).
- **ARAM du chaos** : son propre onglet, sans runes (`chaos.rs`). L'ARAM classique garde les siennes.
- **Marvel Rivals** : l'app demande les stats directement si le relais est refusé (`rivals.rs`).
- **Menu** : « Paramètres » reste toujours visible en bas.

**Site en ligne depuis le 2 janvier 2027** : table `annonces` ajoutée, objet `SALONS` créé. Essais réels réussis sur kairo.ethone.dev : page du téléphone, réponse « accepter », annonce publiée puis retirée.

**Augments et builds de l'ARAM du chaos** : contrôlés sur les 173 champions. Tous ont des augments. Yorick n'a presque pas de données de build chez OP.GG.

**À surveiller** : `valo-direct` a raté une fois sur sept le clic sur « Partie en direct », juste au chargement de la page VALORANT. Cause non trouvée, pas reproduit ensuite.

**Jamais essayé en vrai** : accepter une vraie partie depuis un téléphone, et lire les achats d'un vrai compte.

### 1 janvier 2027 (lot 18 — 0.10.2 : stats Call of Duty, bon jeu détecté, outils de la 0.10.0 corrigés)
- **Stats Call of Duty** (`native/src/cod_stats.rs`, page `w-stats`) : Activision n'a pas d'API publique. Kairo lit le fichier HTML envoyé par Activision après une demande d'accès aux données (`support.activision.com/privacy`). Seuls les tableaux de parties multijoueur sont lus ; courriel, adresse IP et valeur « Skill » (niveau caché) sont ignorés. Parties gardées dans `cod-parties.json`, sans doublon si on ajoute un nouveau fichier. Colonnes connues grâce au projet `chriscrawfordAL/call-of-duty-analysis-and-coach` (aucun code repris). Fichier d'essai inventé : `native/e2e/cod-pc/activision.html`.
- **Bon jeu détecté** (`native/src/jeu_lance.rs`) : chaque Call of Duty est reconnu par son programme (`cod22` à `cod26`, `mp`/`sp`, anciens jeux) et Kairo ouvre sa page. Il faut une vraie fenêtre : `cod26-cod.exe` prépare ses shaders jeu fermé.
- **Outils annoncés en 0.10.0 mais reliés à rien** : `lol_tft_tools.rs`, `social_tools.rs`, `jeux_tools.rs`, `share_card.rs` et `sync_bundle.rs` retirés (encore dans l'historique Git, commit `026c0fe`). La « sync chiffrée » utilisait un mot de passe écrit dans le code et ne restaurait rien. Notes de version corrigées.
- **Refaits avec de vraies données** : classe Call of Duty au hasard, distinctions sur l'accueil VALORANT, XP de la dernière partie dans Objectifs, copie de la page ouverte en image.
- **Bugs corrigés** : bouton « Mini fenêtre » de League cassé par le mode compact, commandes de la recherche sans effet, heure de synchro des comptes inventée au démarrage, Ctrl+Maj+S et Ctrl+Maj+M pris à tous les logiciels.
- **Toutes les pages ouvertes et regardées** : parcours `native/e2e/vue-*.txt` (une photo par page, 7 fichiers, chaque jeu et les réglages). Corrigés : textes coupés (accueil VALORANT, objectifs, armes Call of Duty), bouton qui dépassait sur l'échiquier, vide sur Dota 2, carte Fortnite sans message de chargement, consigne WoW illisible, 9 textes sans traduction anglaise.
- **Infos fausses retirées** : le conseil « Éco prochaine manche » utilisait toujours 1900 crédits ; l'alerte de souhait VALORANT s'affichait sans souhait ; les textes des Team-ups Marvel Rivals étaient traduits mot à mot, ils restent en anglais officiel.
- **Alertes Windows** (`native/src/notify.rs`) : Kairo s'enregistre auprès de Windows, sinon rien ne s'affichait.
- **Score Kairo** (`native/src/score.rs`) ajouté à Call of Duty, Apex Legends, échecs, TETR.IO, Slay the Spire 2, osu! et World of Tanks. Pas de score pour WoW et Minecraft : pas de résultats de parties. Les valeurs de référence sont des estimations, à ajuster avec de vrais joueurs.
- **Compiler sans remplir le disque** : `cargo rustc -j 1 --features e2e -- -C codegen-units=256` demande moins de mémoire que `cargo build`, qui a échoué sur ce PC avec 21 Go libres.
- **À essayer pour de vrai** : un vrai fichier Activision, la détection de Black Ops 7 et Modern Warfare 4, une alerte Windows.
- **WoW** : les royaumes en plusieurs mots ou avec une apostrophe étaient refusés (« Tarren Mill », « Kael'thas »), corrigé. **Slay the Spire 2** : cartes par héros sous les parties récentes.
- **Contrôles** : 401 tests internes et 23 séries d'essais d'écran sans échec, dont `e2e/scores.txt` avec de vrais joueurs (échecs, TETR.IO, osu!, World of Tanks, WoW). Le score d'Apex n'a pas été vu à l'écran : il demande un rang ou un K/D visible.

### 30 décembre 2026 (lot 17 — 0.8.5 : file League Discord, chronologie solde, helpers VALORANT + iOS final)
- **Kairo Desktop `0.8.5`** :
  - `native/src/ov_extra.rs`, `native/src/discord.rs` : `lol_queue_label()` branché sur `/lol-gameflow/v1/session` (`Classé Solo/Duo`, `Classé Flex`, `ARAM`, `Arena`, `Normale`, `Partie rapide`).
  - `native/src/valo_compte.rs` : `wallet_deltas()` affiché dans **Mon compte → Objectifs**, aperçu des **pseudos renommés** (`Ancien ← Nouveau`), `xp_breakdown()`, et préréglages de favoris (`list_fav_presets`, `save_fav_preset`).
  - `native/src/valo_api.rs` : `duel_matrix()` (5×5 agent×agent), `kills_by_round()`, `session_recap()`.
  - Version `0.8.5` (`Cargo.toml`, `CHANGELOG.md`, `CHANGELOG.en.md`, `site/public/data/nouveautes.md`).
- **Kairo iOS (`a87d038`, `Rub19/kairo-prive` branche `ios`)** : bannière profil avec **niveau chevauchant**, **Rang actuel vs Meilleur rang** côte à côte, frise d'emblèmes de rang multi-actes, et **Matrice des duels 5×5** (`valorant-api.com` uniquement).
- **Release `v0.8.4`** publiée sur GitHub (`https://github.com/Rub19/kairo/releases/tag/v0.8.4`), Cloudflare `d386ccf7-0d09-44f9-8814-bdfc0ae3e01f`.

### 30 décembre 2026 (lot 16 — 0.8.4 : Pseudos renommés, Distinctions + vague 3 Kairo iOS)
- **Kairo Desktop `0.8.4`** :
  - `native/src/valo_compte.rs` : suivi local des Riot ID renommés (`record_name_in`, `note_seen_name`, `renamed_names`, affiché dans **Mon compte → Objectifs**).
  - `native/src/valo_api.rs` : calcul local `distinctions()` (MVP, Top Frag, 20+ élim., Multi-kills, Aces, Victoires).
  - Version `0.8.4` (`Cargo.toml`, `CHANGELOG.md`, `CHANGELOG.en.md`, `site/public/data/nouveautes.md`).
- **Kairo iOS (`971ac54`, `Rub19/kairo-prive` branche `ios`)** : cartes de match pleine largeur avec splash art (`valorant-api.com`), badge **MVP**, grille de **Distinctions**, **Récap de session** partageable (`Story | Carré`), graphique horizontal **Tués par manche**, tableau avec **couronne MVP + K/D**, cartes **Rival principal / Meilleur écart**.

### 30 décembre 2026 (lot 15 — Audit mobile complet & vague 2 Kairo iOS)
- **Audit UX mobile complet (49 captures)** : analyse complète de tous les onglets, sous-écrans et carrousels horizontaux (boutique, historique, souhaits, profil, maîtrise d'agent, résumé de carrière multi-actes, chronologies, historique des pseudos, cartes/callouts, agents, armes, contrats). **Zéro asset, logo, texte ni donnée personnelle copiée** : toutes les images viennent uniquement de **valorant-api.com**.
- **Kairo iOS (`0c89f8e`, `Rub19/kairo-prive` branche `ios`)** :
  - **Profils d'apparences** (`c5d0b1d`) : sauvegarde locale, épinglage, dé aléatoire.
  - **Chronologies** : suivi quotidien local du niveau de compte, VP, Radianite et Kingdom Credits (graphiques SwiftUI Charts `30 jours | Tout`).
  - **Historique des pseudos** : suivi local des Riot ID renommés (`PUUID`).
  - **Boutique & Souhaits enrichis** : recherche dans l'historique, compteur d'apparitions des souhaits (`Vu Xx · date` / `Jamais dans ta boutique`), section épinglée *Dans ta boutique en ce moment*.
- **Idées retenues pour la suite (desktop + iOS, design 100 % Kairo)** :
  - Historique local des Riot ID renommés (`PUUID`) côté Windows.
  - Courbes quotidiennes niveau / VP / Radianite / KC côté Windows.
  - Grille de **Distinctions 3×4** sur la fiche joueur (MVP, Top Frag, Headshots, Premiers Sangs, Aces, Clutches, Trades, etc.).
  - Bannière joueur avec **niveau chevauchant**, rang acte / meilleur rang côte à côte, et frise de rangs multi-actes.
  - Cartes de match pleine largeur avec **splash art de carte (`valorant-api.com`)**.
  - **Équipement d'arme** affichant le porte-bonheur équipé à gauche du skin.
  - **Préréglages des Favoris** et **Décomposition XP des derniers matchs** (temps de jeu, victoire, première victoire du jour).
- **Release `v0.8.3`** publiée sur GitHub (`https://github.com/Rub19/kairo/releases/tag/v0.8.3`), `Cargo.lock` poussé (`11ba707`).

### 30 décembre 2026 (lot 14 — 0.8.3 : Fortnite Stats V3 Beta)
- **Relais Cloudflare** (`site/worker.js`, `site/tools/test.mjs`) : ajout de `/api/stats-fortnite-v3` (`lifetime`, `season`, `custom` avec `start`/`end`), vérifié en direct sur la vraie structure JSON V3 (`b63b3552-7b18-4a8f-ab07-3b2cf981f6df`).
- **Kairo Desktop** (`native/src/jeux_stats.rs`) : parseur `fortnite_v3()` complet avec repli V2 automatique, onglets `Depuis tes débuts` / `Cette saison` / `30 jours` / `7 jours`, cartes de modes (Solo, Duo, Trio, Section, Zéro const., Reload), répartition par périphérique, historique du Passe de combat multi-saisons, Top 12 playlists détaillées, et bloc séparé Arène & Tournois. Test unitaire `fortnite_v3_and_v2_compatibility`.
- **Release `v0.8.2`** publiée sur GitHub (`https://github.com/Rub19/kairo/releases/tag/v0.8.2`).
- **Kairo iOS (`e7f5731`)** : CI **Xcode 27 + Xcode 26** 100 % verte (`58/58` tests passés), captures vérifiées (`valo-boutique.png` / `valo-boutique-clair.png`).
- **Version `0.8.3`** : `native/Cargo.toml`, `native/CHANGELOG.md`, `native/CHANGELOG.en.md`, `site/public/data/nouveautes.md`.

### 30 décembre 2026 (lot 13 — 0.8.2 : Discord Rich Presence avec rond map + résumés Boutique/Missions + refonte iOS)
- **Discord Rich Presence** (`native/src/discord.rs`) : affichage épuré `VALORANT · Abyss` / `Reyna · 9–11`, rang dans `large_text`, et icône ronde de la carte (`small_image` = `map_info.mini`, fallback `listViewIcon`).
- **VALORANT Boutique / Missions** (`native/src/valo_compte.rs`) : résumé du nombre de souhaits et de jours d'historique dans Boutique, et compteur/XP des missions hebdomadaires en attente (`QueuedWeeklyMissions`).
- **Kairo iOS (`Rub19/kairo-prive`, branche `ios`)** : refonte inspirée des captures fournies (style original Kairo sombre, zéro asset/logo copié) + nouveaux outils Kairo (Spike 45 s, calculateur d'économie, chances boutique TFT).
- **Version `0.8.2`** : `native/Cargo.toml`, `native/CHANGELOG.md`, `native/CHANGELOG.en.md`, `site/public/data/nouveautes.md`.

### 30 décembre 2026 (lot 12 — 0.8.1 : branchement UI des 4 helpers, zéro warning)
- **Discord Rich Presence** (`native/src/discord.rs`) : `wanted()` remonte aussi la carte VALORANT et le rang (VALORANT / LoL), et `start()` appelle `activity_rich()`.
- **Analyses League — Toi vs repères cible** (`native/src/analyses.rs`) : `progression()` affiche le bloc `bilan::benchmark_rows` (Winrate, CS/min, Morts, Vision/min).
- **VALORANT Partie en direct** (`native/src/page_valo.rs`, `native/ui/pages_valo.slint`) : conseil d'économie prochaine manche (`economy_plan`) et bouton manuel **Spike 45 s** (`vlive-spike` / `spike_timer`).
- **Version `0.8.1`** : `native/Cargo.toml`, `native/CHANGELOG.md`, `native/CHANGELOG.en.md`, `site/public/data/nouveautes.md`.

### 30 décembre 2026 (lot 11 — 0.8.0 : bans CS2, coaching CS2, fiches épinglées, Planificateur TFT, économie/Spike VALO, comparateur cible, Discord enrichi)
- **CS2 — Alerte bans VAC/jeu & coaching** (`site/worker.js`, `site/tools/test.mjs`, `native/src/cs2.rs`, `native/src/jeux_stats.rs`) : relais `/api/steam-bans`, suivi des SteamID croisés en partie (`note_seen_steam`), carte `vac_summary` et carte **Axes de progression CS2** (`coaching` : morts moyennes, HS%, arme la plus rentable).
- **Fiches/lineups épinglées** (`native/src/fiches.rs`) : bouton **Épingler / Épinglée** par jeu (`rw-fiche-pin-<game>`), `fiches::pinned(game)`.
- **VALORANT — Économie & timer Spike** (`native/src/valo_api.rs`) : `economy_plan()` et `spike_timer()` (45 s, repères 7 s / 3,5 s).
- **TFT — Export Planificateur Riot** (`native/src/tft_plateau.rs`, `native/ui/tft_plus.slint`) : bouton **Planificateur Riot** (`tb-riot`) générant le code hex officiel `01...TFTSetXX`.
- **Comparateur « Moi vs cible »** (`native/src/bilan.rs`) : `benchmark_rows()`.
- **Discord Rich Presence enrichi** (`native/src/discord.rs`) : `activity_rich()` avec carte et rang.
- **Nettoyage warning** (`native/src/annee.rs`) : `accounts()` marqué `#[cfg(test)]`.
- **Version `0.8.0`** : `native/Cargo.toml`, `native/CHANGELOG.md`, `native/CHANGELOG.en.md`, `site/public/data/nouveautes.md`.

### 30 décembre 2026 (lot 9 — overlay TFT en partie, comparateur d'armes Apex, release 0.7.9)
- **Overlay TFT en partie** (`native/src/store.rs`, `native/src/ov_extra.rs`, `native/src/page_misc.rs`, `native/src/tft_kit.rs`, `native/src/overlay.rs`, `native/ui/overlay.slint`) : détection des parties TFT via Live Client Data ou LCU (`/lol-gameflow/v1/session`), barre compacte des chances de boutique (1 à 5 PO) pour le niveau sélectionné + compo active, déplaçable avec Alt+M, bouton d'activation et sélecteur de niveau sur `t-chances`.
- **Comparateur d'armes Apex Legends** (`native/src/page_jeux.rs`) : menu **Comparer avec…** sur `a-armes-fiche`, tableau comparatif (dégâts corps/tête/jambes, cadence, chargeur, DPS, rechargements, TTK estimé 150/175/200 PV), écarts colorés, boutons **Inverser** et **Effacer**.
- **Diagnostic démarrage** : confirmé que `kairo.exe` démarre sans crash (`demarrage.txt` est supprimé après 8 s) ; le message de secours vu venait d'arrêts répétés avant les 8 secondes.
- **Version `0.7.9`** : `native/Cargo.toml`, `native/CHANGELOG.md`, `native/CHANGELOG.en.md`, `site/public/data/nouveautes.md`.
- **Correctif doublon de compte VALORANT** (`native/src/comptes.rs`) : évite d'afficher deux fois le même compte (ex. `Rub19 #Boss`) pendant l'initialisation quand `a.vself` n'est pas encore chargé ; réutilise et coche la ligne existante (`valo_rows`).
- **Mise à jour automatique élargie** (`native/src/jeux_stats.rs`) : `TRACKED` et `daily()` couvrent désormais les 13 jeux à API (`deadlock`, `dota`, `rivals`, `echecs`, `tetrio`, `fortnite`, `pubg`, `cs2`, `apex`, `wot`, `osu`, `wow`, `minecraft`) hors partie.
- **VALORANT — `Groupe` selon l'état du jeu** (`native/src/main.rs`, `native/src/valo_compte.rs`, `native/ui/valo_compte.slint`) : jeu ouvert (`vopen`), `Groupe` apparaît en onglet à part dans la barre latérale ; jeu fermé, il reste accessible en 6e onglet dans **Mon compte**.
- **Actualisation forcée & auto-fetch OP.GG (LoL/TFT/VALORANT)** (`native/src/main.rs`, `native/src/valo_compte.rs`, `native/src/jeux_stats.rs`) : `F5` / `retry` et `vc-refresh` vident le cache OP.GG (`public::forget()`) avant de recharger ; `daily()` et `after()` rafraîchissent aussi LoL et VALORANT hors partie sans relancer le jeu.

### 29 décembre 2026 (lot 8 — Hearthstone, comparaison CoD, release 0.7.8)
- **Hearthstone sur Battle.net** (`site/bnet.js`, `site/worker.js`, `native/src/wow.rs`, `native/src/jeux_stats.rs`) : recherche de cartes officielles via `hs:<carte>`.
- **Call of Duty — comparaison de cadence** (`native/src/cod.rs`) : écart en % par rapport à la moyenne de la catégorie sur la fiche arme.
- **Version `0.7.8`** : `native/Cargo.toml`, `native/CHANGELOG.md`, `native/CHANGELOG.en.md`, `site/public/data/nouveautes.md`, signature et publication sur GitHub Releases + redéploiement du site + installation locale `kairo.exe`.

### 29 décembre 2026 (lot 7 — finitions : Battle.net SC2/D3, visuels dédiés, MCP, alertes bureau, CoD TTK, Rivals FR)
- **Battle.net élargi** (`site/bnet.js`, `site/worker.js`, `native/src/wow.rs`, `native/src/jeux_stats.rs`) : prise en charge de **World of Warcraft**, **StarCraft II** (`sc2:realm:id`) et **Diablo III** (`d3:BattleTag#1234`) via `/api/stats-bnet`.
- **Visuels dédiés** (`native/assets/games/{wot,osu,wow,minecraft}.webp`, `native/src/images.rs`, `native/src/welcome.rs`) : 4 bannières originales 800×450 WebP intégrées à la place des fonds temporaires.
- **Marvel Rivals — traduction FR des termes courants** (`native/src/teamups.rs`) : rôles et termes clés traduits en français (`Avant-garde`, `Duelliste`, `Stratège`, `Dégâts`, `Soin`, `Délai`, `Bouclier`, etc.).
- **Call of Duty — TTK estimé** (`native/src/cod.rs`) : calcul `ttk_ms(dmg, rpm, 100)` affiché sur les armes quand les données sont disponibles.
- **Alertes bureau Windows** (`native/src/notify.rs`, `desktopAlerts` dans **Paramètres → Général**) : notifications toast opt-in, limitées (cooldown 60 s), coupées en `offscreen`/`readonly`, branchées sur `ReadyCheck` League et `PREGAME` VALORANT.
- **Serveur MCP local (`kairo.exe --mcp`)** (`native/src/mcp.rs`, `native/src/main.rs`) : serveur JSON-RPC 2.0 stdin/stdout exposant `kairo_summary`, `kairo_games` et `kairo_settings` (aucun secret ni jeton exposé).
- *Constat* : **League builds/runes multiples** existait déjà dans `native/src/mes_builds.rs`.
- **Déploiement & tests** : Worker `kairo` déployé (`9bfcb4f5-e678-4722-bbd2-7aca1af22c30`), `node tools/test.mjs` (`ok`), `cargo test` (**`382` OK, `0` échec, `3` ignorés, `0` warning**), `kairo.exe` release compilé (`55,6 Mo`).

### 29 décembre 2026 (lot 6 — Minecraft, calculateur boutique TFT, partages par code, PGN, TETR.IO)
- **Minecraft** (`minecraft`, route `m-stats`, `native/src/minecraft.rs`) : nouveau jeu **sans aucune clé** (profil Mojang, skin/avatar, UUID, dernière version stable/snapshot, et lecture locale de `.minecraft/saves`), icône vectorielle dans `native/ui/mark.slint`.
- **TFT — Calculateur de probabilités de boutique** (`t-chances` dans `nav("tft")`, `native/src/tft_kit.rs`) : page complète avec choix du niveau (`Niv. 3` → `Niv. 10`), probabilités officielles par coût (`1` à `5 PO`), et espérance sur `10` relances (`20 PO`) / `25` relances (`50 PO`).
- **Call of Duty — Partage de classes par code** (`native/src/cod.rs`, `native/ui/cod.slint`) : boutons **Code** / **Importer** (format `KCOD` vérifié).
- **VALORANT / CS2 — Partage de fiches/lineups par code** (`native/src/fiches.rs`) : bouton **Copier le code** (format `KLIN` vérifié).
- **Échecs — Export PGN** (`native/src/echiquier.rs`, `native/ui/echiquier.slint`) : bouton **Copier PGN** sur l'échiquier local.
- **TETR.IO** (`native/src/tetrio.rs`) : ajout de la carte **Moyenne récente** (`APM`, `PPS`, `VS` sur les derniers duels).
- **Nettoyage des warnings** (`wot::valid`, `osu::valid`, `riot_web::settle`, `tft_kit`) — `cargo test` : **`380` OK, `0` échec, `3` ignorés, `0` warning**, `kairo.exe` release compilé (`55,5 Mo`).

### 29 décembre 2026 (lot 5 — socle commun, cache VALO, PandaScore, Dota 2)
- **Daltoniens dans les overlays** (`native/src/overlay.rs`) : `Theme.color_safe` est maintenant propagé à la fenêtre d'overlay à la création et à chaque rafraîchissement.
- **Rendu logiciel de secours & Mode léger en partie** (`native/src/store.rs`, `native/src/main.rs`, `native/src/page_misc.rs`, `native/src/page_valo.rs`) : deux nouveaux réglages dans **Paramètres → Apparence** (`softRender` active `SLINT_BACKEND=winit-software` au prochain lancement pour les écrans noirs sur PC portable ; `lightInGame` espace le polling pendant une partie).
- **VALORANT — cache hors connexion par `puuid`** (`native/src/valo_compte.rs`) : boutique, missions, passe et objectifs sont sauvegardés et réaffichés instantanément au changement de compte si la session Riot n'est pas connectée (aucun jeton ni cookie stocké).
- **Dota 2** (`native/src/dota.rs`, `native/src/jeux_stats.rs`) : ajout de la carte **Temps des objectifs** (runes de rivière/or/sagesse, bassin de lotus, Tourmenteur, Roshan).
- **Matchs pro multi-jeux (PandaScore)** (`native/src/matchs.rs`) : prise en charge de `esport-global` (CS2, VALORANT, Dota 2, Rocket League) en complément de League (OP.GG).
- **TFT** (`native/src/tft_kit.rs`) : ajout de `odds_list()` (carte prête des probabilités de boutique par niveau).

### 29 décembre 2026 (lot 4 — déploiement Worker + 3 nouveaux jeux + `kairo.exe`)
- **Binaire renommé `ethra.exe` → `kairo.exe`** (`native/Cargo.toml`, `native/release.ps1`, `native/e2e/run.ps1`, `native/snap.ps1`, `native/setup/src/engine.rs`, `native/setup/src/main.rs`). L'installeur arrête et supprime automatiquement l'ancien `ethra.exe` ; le dossier de données (`dev.ethone.ethra`) reste identique pour ne perdre aucune donnée.
- **Tests Rust** : `cargo test` (`379` OK, `0` échec, `3` ignorés).
- **Worker `kairo` déployé en ligne** sur `https://kairo.ethone.dev` (version `1e6b46af-b041-4040-b054-5b7bfc504c17`). Endpoints testés en direct : `/api/esport-global?game=lol` (`200`), `/api/stats-osu?name=peppy&mode=osu` (`200`), `/api/stats-wot` (`404`, auth OK), `/api/stats-bnet` (`404`, OAuth OK).
- **3 nouveaux jeux branchés dans l'app Windows** (zéro clé côté joueur, passent tous par le relais `kairo.ethone.dev`) :
  - **World of Tanks** (`wot`, route `x-stats`, module `native/src/wot.rs`, détection `WorldOfTanks.exe`).
  - **osu!** (`osu`, route `u-stats`, module `native/src/osu.rs`, détection `osu!.exe`).
  - **World of Warcraft / Battle.net** (`wow`, route `b-stats`, module `native/src/wow.rs`, détection `Wow.exe`).
- Intégrés dans `main.rs`, `jeux_stats.rs`, `page_jeux.rs`, `page_misc.rs`, `tabs.rs`, `discord.rs`, `joueurs.rs`, `temps.rs`, `annee.rs`, `update.rs`, `welcome.rs`, `images.rs`, `jeu_lance.rs` et `native/ui/mark.slint` (icônes vectorielles).
- *Note* : `wot`, `osu` et `wow` réutilisent temporairement des images de fond existantes (`images.rs`) ; à remplacer par leurs visuels dédiés si souhaité.

### 29 décembre 2026 (lot 3 — relais serveur complets)
- **Relais Worker ajoutés et testés** (`site/tools/test.mjs` : `ok`) :
  - `site/osu.js` → `/api/stats-osu` (`OSU_CLIENT_ID` / `OSU_CLIENT_SECRET`).
  - `site/bnet.js` → `/api/stats-bnet` (`BNET_CLIENT_ID` / `BNET_CLIENT_SECRET`, profil WoW).
  - `site/pandascore.js` → `/api/esport-global` (`PANDASCORE_KEY`, matchs LoL/CS2/VALORANT/Dota 2/Rocket League).
- **12 secrets Cloudflare actifs** sur `kairo` : `ADMIN_KEY`, `APEX_KEY`, `BNET_CLIENT_ID`, `BNET_CLIENT_SECRET`, `FACEIT_KEY`, `FORTNITE_KEY`, `OSU_CLIENT_ID`, `OSU_CLIENT_SECRET`, `PANDASCORE_KEY`, `PUBG_KEY`, `STEAM_KEY`, `WG_APP_ID`.
- *Note* : ces 4 nouveaux relais (`stats-wot`, `stats-osu`, `stats-bnet`, `esport-global`) sont poussés sur `refonte-lol`, pas encore déployés sur Cloudflare (`npx wrangler deploy`) ni reliés à des écrans dédiés dans l'app Windows.

### 29 décembre 2026 (lot 2)
- **World of Tanks (relais serveur prêt)** : ajout de `site/wot.js` et de la route `/api/stats-wot` dans `site/worker.js` (utilise `env.WG_APP_ID`, aucune clé côté joueur), avec tests dans `site/tools/test.mjs` (`ok`).
- **PUBG** (`native/src/pubg.rs`) : extraction de `walkDistance` / `rideDistance` et ajout des cartes **Bilan de survie** (survie moyenne, Top 10 récent, dégâts moyens, distance moyenne) et **Tes cartes récentes** (sans aucun appel API supplémentaire).
- **CS2** (`native/src/cs2.rs`, `native/src/jeux_stats.rs`) : ajout de la carte **Bans et picks Premier** classée selon les victoires par carte (jouée au moins 2 fois).
- **TFT** (`native/src/tft_kit.rs`) : ajout de la table officielle des probabilités de boutique (`SHOP_ODDS`) et des fonctions `shop_odds` / `expected_hits` pour préparer l'UI/overlay du calculateur.
- **Secrets Cloudflare (`kairo`)** : `ADMIN_KEY`, `WG_APP_ID`, `OSU_CLIENT_ID` et `OSU_CLIENT_SECRET` ajoutées (9 secrets actifs au total avec `STEAM_KEY`, `FORTNITE_KEY`, `APEX_KEY`, `PUBG_KEY`, `FACEIT_KEY`).
- **Tests** : `node tools/test.mjs` (`ok`) et `cargo test` (`376` OK, `0` échec, `3` ignorés).

### 29 décembre 2026
- **Suppression de `docs/RESTE-A-FAIRE.md`** dans le dépôt public, remplacé par cette feuille de route (`feuille-de-route.md`). Le lien dans [`docs/a-faire/README.md`](docs/a-faire/README.md) a été mis à jour.
- **Comptes Riot séparés (VALORANT)** :
  - `native/src/riot_web.rs` : le compte choisi (`rw-valo-choisi` / `riot-choisi.json`) et les comptes vus en jeu (`rw-valo-vus` / `riot-vus.json`) sont maintenant enregistrés sans aucun jeton ni cookie. `settle()` ne réinitialise plus le choix quand une partie est en cours ou qu'un autre compte est ouvert.
  - `native/src/comptes.rs` : ajout de la ligne « Suivre le jeu » (`compte:auto`) pour revenir au suivi automatique.
  - `native/src/page_valo.rs` : `poll_valo` garde `a.vself` sur le compte choisi et enregistre tout compte vu dans le jeu ; `load_live` et `render_live` utilisent toujours le compte du jeu (`riot_web::here()`), avec `as_account()` pour ne jamais mélanger les sessions.
  - `native/src/valo_compte.rs` : objectif de rang (`rw-vgoal-<puuid>`) séparé par compte, et `a.render_shell()` appelé tout de suite après une connexion `vc-login` pour rafraîchir le menu des comptes sans relancer Kairo.
- **Zéro clé côté utilisateur (relais serveur `kairo.ethone.dev`)** :
  - Vérifié sur Cloudflare (`kairo`) : `STEAM_KEY`, `FORTNITE_KEY`, `APEX_KEY`, `PUBG_KEY` et `FACEIT_KEY` sont déjà configurées côté serveur. Seule `ADMIN_KEY` reste à poser pour `/admin`.
  - `native/src/jeux_stats.rs` : retrait des champs/liens demandant une clé personnelle sur les écrans CS2, Fortnite et Apex, et messages d'erreur adaptés.
- **Version publique — joueurs masqués et niveaux visibles (VALORANT, Partie en direct)** :
  - **Pseudos cachés visibles** : dans `native/src/page_valo.rs`, Kairo demande désormais les Riot ID de tous les joueurs (`v_names`), y compris ceux qui ont `Incognito = true`, et affiche leur nom, leur `#tag`, le lien vers leur profil, leur équipement nommé, et les actions du clic droit (inviter, ajouter en ami, copier le Riot ID).
  - **Valeurs cachées visibles** : `veiled()` renvoie toujours `false`. Le rang, le meilleur rang, les victoires, le taux de victoire, le nombre de parties, la forme récente (5 dernières), les stats récentes (HS, K/D), la moyenne d'équipe et les groupes probables sont maintenant affichés pour tous les joueurs en public.
  - **Niveau du compte visible** : `parse_live` lit toujours `PlayerIdentity.AccountLevel` même lorsque `HideAccountLevel` vaut `true`, et `render_live` ne masque plus le niveau. Si Riot n'envoie aucun niveau (`0`), Kairo affiche `niveau masqué`.
  - **Tests mis à jour** : tests unitaires de `native/src/page_valo.rs` et scénarios e2e `native/e2e/valo-direct.txt` et `native/e2e/comptes.txt`.
- **Rappel de règle Riot** : afficher les pseudos, rangs, stats et niveaux des joueurs masqués dans la version publique va à l'encontre des règles de confidentialité du portail développeur Riot (choix assumé de Rub19, noté ici pour mémoire).
- **Note pour LoL** : en mode streamer sur League of Legends, le client local n'envoie tout simplement pas le pseudo des joueurs anonymes ; il n'est donc pas lu par `ov_extra.rs` / `page_builds.rs` (seules les données envoyées localement par le client sont utilisées).

### Versions précédentes déjà publiées
- **0.7.7 (29 décembre 2026)** : accueil immédiat, sauvegarde automatique des parties pour tous les jeux (VALORANT, League, TFT, Deadlock, Dota 2, Marvel Rivals, Fortnite, PUBG), priorité aux images de la page ouverte, mode petite fenêtre.
- **0.7.5 / 0.7.6 (29 décembre 2026)** : Call of Duty (jeux installés, armes, atouts, classes), plusieurs comptes, marché nocturne VALORANT, profils VALORANT plus complets, conseils en partie, sélection auto de la carte graphique économe sur PC portable.
- **0.7.4** : overlays plein écran et Alt+M, partie en direct VALORANT, boutique Fortnite, sensi et viseurs lus automatiquement, matchs pro, jeux offerts centralisés, page Amis et profils jeu fermé.
- **0.7.2 / 0.7.3** : mises à jour automatiques, menu des jeux, Nouveautés, souhaits, passe et groupe VALORANT, anglais complet.

## À faire maintenant

### Priorité 1 — Vérifications en vrai des ajouts du 29 décembre
- [ ] **Comptes Riot séparés** (codé, 374 tests unitaires OK) : vérifier en vrai avec deux comptes Riot que le jeu ouvert sur B laisse tout le reste sur A (y compris après redémarrage) et que « Partie en direct » suit bien B. Ancienne spec : [`docs/a-faire/comptes-riot.md`](docs/a-faire/comptes-riot.md).
- [ ] **Cache par puuid** pour boutique/missions/passe VALORANT lors d'un changement de compte jeu fermé (complément de `comptes-riot.md`).

### Priorité 2 — Vérifications en vrai
- [ ] Sauvegarde automatique après une vraie partie dans chaque jeu (0.7.7).
- [ ] Connexion d'un deuxième compte Riot et partage d'un viseur (VALORANT fermé).
- [ ] Coller dans VALORANT un code de viseur copié depuis Kairo (tester hors Europe).
- [ ] Alt+M, overlay VALORANT en fenêtré plein écran, passage au stand de tir.
- [ ] Call of Duty : détection Battle.net et anciens jeux lancés.
- [ ] Écran noir chez un ami sur PC portable (réglage NVIDIA DXGI / fallback logiciel).
- [ ] Overlays LoL, rôles ennemis en sélection (patch 27.1), page Défis, carte « Où tu meurs », annonces vocales.
- [ ] Overlay Rocket League dans une vraie partie (`TAStatsAPI.ini`, port 49123, noms d'arènes).
- [ ] PUBG : demande de hausse de limite (10 → 100 RPM), voir [`docs/PUBG-A-FAIRE.md`](docs/PUBG-A-FAIRE.md).
- [ ] Site `kairo.ethone.dev` : secret `ADMIN_KEY` sur Cloudflare, mentions légales (`site/public/legal.js`), relecture conditions FACEIT.

### Priorité 3 — Évolutions proposées (à valider par Rub19 avant de coder)
- Voir le plan détaillé par jeu (existant + nouveaux jeux candidats) et choisir les lots à lancer.
- Suivre la refonte **League of Legends: New Dawn** annoncée pour 2027 (changement du client).

## Repères utiles
- Règles techniques et pièges Slint : [`HANDOFF-RUST.md`](HANDOFF-RUST.md)
- Étude des jeux et APIs : [`docs/JEUX.md`](docs/JEUX.md)
- Overlays : [`docs/OVERLAYS.md`](docs/OVERLAYS.md)
- Idées précédentes : [`docs/IDEES.md`](docs/IDEES.md), [`docs/IDEES-2.md`](docs/IDEES-2.md)
- Historique et feuille de route antérieure : [`docs/ROADMAP.md`](docs/ROADMAP.md)
