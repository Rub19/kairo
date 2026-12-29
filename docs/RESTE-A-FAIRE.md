# Reprise de Kairo

État du 29 décembre 2026. Tout le code est sur GitHub, branche `refonte-lol`. La version 0.7.7 est la dernière publiée. Le site est en ligne.

**À coder en premier : le dossier [`a-faire`](a-faire/README.md).**

Pour Rub19 : une fois sur l'autre PC, dis à Claude « ouvre `docs/RESTE-A-FAIRE.md` du dépôt Rub19/kairo, branche `refonte-lol`, et branche tout ».

## Consignes pour Claude

- Lire d'abord `HANDOFF-RUST.md` : aucun commentaire dans le code, français simple, commits au nom de Rub19, sans coauteur.
- Demander à Rub19 avant de publier la version et avant de mettre le site en ligne.
- Ne jamais afficher ni envoyer sur GitHub la clé de signature, la clé d'admin ou `site/.dev.vars`.
- Dans les essais, ne rien écrire dans les vrais clients de jeu : `KAIRO_READONLY=1` et `KAIRO_OFFSCREEN=1`.
- Ne jamais recréer un dépôt nommé `ethra` : les anciennes versions de Kairo passent par sa redirection.

## 0. Version 0.7.7, publiée le 29 décembre 2026

- [x] Accueil visible dès la première image, avec personnage préféré, victoires et journée.
- [x] Parties gardées toutes seules : VALORANT, League et TFT à l'ouverture et après chaque partie. Deadlock, Dota 2, Marvel Rivals, Fortnite et PUBG après la fermeture du jeu.
- [x] Images de la page ouverte en premier, interface réduite dans une petite fenêtre.
- [ ] À vérifier en vrai : la sauvegarde après une vraie partie, dans chaque jeu.
- [x] Publiée sur GitHub, site à jour.
- [ ] Version privée 0.7.7 à installer sur le PC de Rub19.

## 1. Versions 0.7.5 et 0.7.6, publiées le 29 décembre 2026

Reste à vérifier dans cette version : les cases vides.

- [x] Passe : lignes de récompenses pleines. Potes du groupe en vert dans les parties. Boutons de fenêtre moins près du bord.
- [x] Boutique : trois soldes de même taille, nouvel essai après une erreur, marché nocturne caché avec des cartes à retourner.
- [x] Plusieurs comptes depuis le bas à gauche. Viseurs partagés d'un compte à l'autre.
- [x] Groupe dans son propre onglet, menus plus grands sur les grands écrans.
- [x] Partie en direct : équipement, conseils selon le score et les dernières parties.
- [x] Overlay VALORANT : tirs à la tête et K/D récents. Camp de départ seulement pendant le choix des agents.
- [x] Badges à la fin des parties VALORANT.
- [x] Pseudos bloqués sur « … » après un refus de Riot.
- [x] Profil VALORANT : actes précédents, tableaux agents, cartes et armes plus complets, parties chargées d'un coup.
- [x] Pseudo d'un pote masqué affiché quand il est dans ton groupe. Niveau à côté des joueurs, ou « niveau masqué ».
- [x] Jeux offerts : magasin affiché, Steam et Epic Games en premier.
- [x] PC portables : carte graphique économe choisie toute seule. À vérifier chez un pote qui a l'écran noir.
- [ ] Écran noir chez un pote alors que son stream montre Kairo : essayer d'abord le réglage NVIDIA « Méthode présente Vulkan/OpenGL » sur « Préférer la superposition sur la chaîne d'échange DXGI ». Si ça ne suffit pas, étudier un affichage sans carte graphique.
- [ ] À vérifier avec de vrais comptes : connexion d'un deuxième compte Riot, partage d'un viseur (VALORANT fermé).
- Impossible : éliminations et tirs à la tête manche par manche pendant la partie. Riot ne les donne qu'à la fin.

### Call of Duty

- [x] Une seule entrée « Call of Duty » : jeux installés (Steam et Battle.net), temps de jeu Steam, actualités, armes, atouts, équipement et classes.
- [ ] À vérifier : détection d'un jeu installé avec Battle.net, et des anciens jeux quand ils sont lancés.
- Les textes viennent du wiki Call of Duty (licence CC BY-SA, à citer). Ne pas copier les classes de codmunity.gg ni de wzstats.gg : leurs règles l'interdisent.
- Statistiques : Activision ne donne pas d'accès public.
- Pas d'overlay qui lit le jeu : l'anti-triche Ricochet peut bannir.

## Fait dans la 0.7.4

La 0.7.2 et la 0.7.3 sont publiées depuis le 27 décembre 2026. Demandé par Rub19 pour la 0.7.4 :

- [x] Statut Discord allumé de base, avec une petite fenêtre qui prévient et un bouton pour le couper. Codé.
- [x] Un meilleur clic droit sur l'icône de Kairo, près de l'heure : un menu aux couleurs de Kairo, avec le logo et des raccourcis (accueil, partie en direct, overlays, paramètres, quitter), au lieu du menu blanc de Windows. Codé.
- [x] Clic droit sur un ami VALORANT, page Groupe : carrière, skins s'il joue dans la même partie, inviter, copier le Riot ID. Codé.
- [x] Page Amis dans League, TFT et les autres jeux, avec clic droit, et clic droit sur les joueurs dans les parties. Hors d'une partie, Riot ne donne pas les skins équipés d'un ami : Kairo garde ceux vus en partie.
- [x] Profils des amis et adversaires League et VALORANT quand le jeu est fermé (OP.GG).
- [x] Compte et image du jeu ouvert en bas à gauche, boutons de fenêtre refaits.
- [x] Overlay VALORANT : caché au stand de tir, Tab et les flèches pour le déplacer.
- [x] Overlays : Alt+M pour déplacer un bloc en jeu (souris ou flèches), panneau VALORANT compact, alerte et bouton Corriger si le jeu est en plein écran exclusif.
- [x] Partie en direct VALORANT en attente : rang, dernières parties, cartes du moment.
- [x] Carte « Session du jour » de League : montre la dernière session quand rien n'est joué.
- [x] Champions : plus de grille affichée un instant avant le tableau.
- [x] Matchs pro : les deux logos face à face, rangés par jour.
- [x] Boutique et nouveautés Fortnite : rangées comme dans le jeu, fiche en grand au clic.
- [x] Sensi (VALORANT, CS2, Apex) et viseurs VALORANT lus tout seuls. Le DPI reste à écrire, il est réglé dans la souris.
- [x] « Jeux offerts » retiré du menu de chaque jeu, une seule entrée en bas du menu des jeux.
- [ ] À vérifier : coller dans VALORANT un code de viseur copié depuis Kairo. Adresse des réglages testée en Europe seulement.
- [ ] À vérifier dans une vraie partie : Alt+M, overlay en fenêtré plein écran, passage par le stand de tir.
- [x] « Ta semaine » et son image à partager : image et logo de chaque jeu. Codé.
- [x] Cartes de l'accueil League : « Un seul objectif » et « J'ai le temps ? » pouvaient s'ouvrir sur des listes vides quand les parties ne sont pas chargées. Elles attendent maintenant les parties. À confirmer par Rub19.

**Publier une version**, sur le PC qui a `kairo-updater.key` dans le dossier `.tauri` du compte Windows :

1. `native/Cargo.toml`, `CHANGELOG.md`, `CHANGELOG.en.md`, puis la copie `site/public/data/nouveautes.md` sans les commentaires.
2. Dans `native` : `cargo test`.
3. Recompiler aussi l'installeur, sinon il garde l'ancien numéro : `cargo build --release` dans `native/setup`.
   Compiler vite (6 à 8 minutes au lieu de 25) : `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=134217728 cargo build --release -j 16`. Il faut environ 12 Go de mémoire libre. L'app fait alors 47 Mo au lieu de 39.
4. `powershell -NoProfile -ExecutionPolicy Bypass -File release.ps1 -SkipBuild -Notes "…"` emballe et signe. Contrôler avec `outils/verifier.py` du dépôt privé.
5. Avec l'accord de Rub19, créer la version sur GitHub avec l'installeur, sa signature, `latest.json` et une copie nommée `Kairo-Setup.exe`.
6. Vérifier `releases/latest/download/latest.json`, puis mettre le site en ligne.

## 2. Mettre le site en ligne

Le site est en ligne depuis le 26 décembre 2026, avec la base `kairo-stats` et les clés. Il reste, dans le dossier `site` :

1. Ouvrir la page admin : il manque le secret `ADMIN_KEY` sur le Worker `kairo`. Tant qu'il n'existe pas, `/admin` reste fermé.
   - Vérifier d'abord s'il est déjà là : `npx wrangler secret list --name kairo`.
   - S'il manque, donner cette commande à Rub19, qui la lance lui-même dans PowerShell. Elle crée un mot de passe au hasard, le copie et l'envoie à Cloudflare sans l'afficher :

     ```powershell
     $k = [guid]::NewGuid().ToString('N'); Set-Clipboard $k; $k | npx wrangler secret put ADMIN_KEY --name kairo
     ```

   - Rub19 colle ensuite le mot de passe dans son gestionnaire de mots de passe, puis essaie https://kairo.ethone.dev/admin.
   - Ne jamais écrire ce mot de passe dans un fichier, un dépôt (même privé) ou une conversation. S'il est perdu, relancer la commande.

Pour une mise à jour : `node tools/test.mjs`, puis `wrangler deploy` avec l'accord de Rub19. Pas de tâche programmée : le compte gratuit en a déjà 5, donc le site efface lui-même les vieux compteurs.

À compléter dans `site/public/legal.js` :

- Le téléphone de l'hébergeur Cloudflare, non trouvé.
- L'identité de l'éditeur, si Kairo rapporte de l'argent un jour.
- Si possible, une relecture par une personne du métier : ces pages réduisent les risques, elles ne les suppriment pas.

## 3. Joueurs VALORANT masqués

Fait : le rang, le niveau, la forme, les stats et les groupes devinés d'un joueur masqué ne s'affichent plus, et Kairo ne les demande plus. Le nom reste caché.

La version personnelle de Rub19 se prépare avec le dépôt privé `Rub19/kairo-prive` : lire son `README.md`. Elle ne se publie pas.

## 4. Autres points à décider, règles de Riot

Détail dans `docs/OVERLAYS.md`. Seul le point 2 a été corrigé.

1. VALORANT : le rang et les stats des autres joueurs de la partie s'affichent sans leur accord, alors que Riot le demande.
2. League : un nom caché par le mode streamer reste caché (« Nom non affiché »). C'est corrigé dans le code, à vérifier avec le vrai client.
3. Vérifier si Kairo est enregistré sur le portail développeur de Riot.

## 5. À vérifier

- Les nouveaux overlays et les rôles ennemis dans une vraie partie de League.
- Les joueurs masqués dans une vraie partie de VALORANT.
- Logo choisi dans Paramètres, Apparence : regarder la barre des tâches et l'icône près de l'heure sur une vraie session Windows.
- Thème de Noël : il s'enlève tout seul le 7 janvier 2027 (`festive` dans `native/src/welcome.rs`). Rien à publier ce jour-là, mais la version 0.7.2 doit être installée avant.
- Échiquier (`native/src/echiquier.rs`) : il ne lit jamais une partie en ligne. Ne pas ajouter d'aide en direct sur Chess.com ou Lichess, c'est de la triche contre un joueur.
- Rush Classé, le jour où la saison 2027 ouvre : la date exacte n'est pas annoncée, `native/src/saison.rs` suppose le 7 janvier 2027. Changer `START` dès que Riot la donne, et vérifier les 15 victoires et l'honneur 3.
- Annonces vocales (`native/src/voix.rs`) : la voix de Windows n'a jamais été écoutée en vraie partie. Coupées par défaut.
- Alerte de boutique Fortnite, sauvegarde et restauration sur un deuxième PC, limite de temps de jeu : à essayer une fois en vrai.
- Rocket League avec le vrai jeu. Le code a été essayé avec un faux jeu, `native/tools/faux_rocket.py`, et le scénario `native/e2e/rocket.txt` (`KAIRO_RL_DIR` indique le faux dossier de réglages). À confirmer : le fichier modifié (`TAStatsAPI.ini` s'il existe, sinon `DefaultStatsAPI.ini`), le port 49123, le fait qu'une mise à jour du jeu ne remette pas le réglage à zéro, et les noms des arènes. La [page officielle](https://www.rocketleague.com/en/developer/stats-api) refuse la lecture automatique : la relire dans un navigateur, conditions d'utilisation comprises, avant de publier.
- L'heure exacte du début de la saison 2027. Le code prend le 7 janvier 2027 à minuit.
- La mémoire, comparée à la 0.7.1. Maximum vu pendant les essais : 245 Mo, en version de développement.
- La tier list par rang : elle demande les chiffres à OP.GG champion par champion. Vérifier que c'est accepté.

## 6. Idées pas commencées

La liste complète, 50 idées triées avec leurs sources : `docs/IDEES.md`.

- Lineups VALORANT et fiche joueur Counter-Strike 2.
- Overlay TFT : fiche de composition choisie avant la partie, recettes d'objets.
- PUBG : la clé est un secret du Worker `kairo` et le site répond. Ne jamais l'écrire dans un dépôt, même privé. Suite dans `docs/PUBG-A-FAIRE.md`.
- Suivre la refonte de League annoncée pour 2027 : elle change le client dont Kairo dépend.
